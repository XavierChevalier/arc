//! Shaders and the state each kind of pass runs with.

use crate::maker::{Maker, texture_entry};
use crate::records::{ClipRecord, FrameRecord, Instance, RegionRecord, StopRecord};
use std::collections::HashMap;

/// Blurs average light, which needs more than eight bits in the shadows.
pub(crate) const LIGHT_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

#[derive(Debug)]
pub(crate) struct Pipelines {
    /// Everything of the display list.
    pub shapes: wgpu::RenderPipeline,
    /// First reduction of a blur, from encoded colours to light.
    pub gather: wgpu::RenderPipeline,
    pub reduce: wgpu::RenderPipeline,
    pub enlarge: wgpu::RenderPipeline,
    /// From the frame drawn aside to the target.
    pub copy: wgpu::RenderPipeline,
    pub frame_layout: wgpu::BindGroupLayout,
    region_layout: wgpu::PipelineLayout,
    passes: wgpu::ShaderModule,
    reductions: HashMap<wgpu::TextureFormat, wgpu::RenderPipeline>,
}

/// The format frames are composed in, for a target of `format`.
///
/// Colours are blended encoded, as designers and Chromium expect, so the target can only be
/// painted directly if it does not decode what it stores.
pub(crate) fn canvas_format(format: wgpu::TextureFormat) -> wgpu::TextureFormat {
    match format.remove_srgb_suffix() {
        wgpu::TextureFormat::Bgra8Unorm => wgpu::TextureFormat::Bgra8Unorm,
        _ => wgpu::TextureFormat::Rgba8Unorm,
    }
}

fn stores_light(format: wgpu::TextureFormat) -> bool {
    format.is_srgb() || format == wgpu::TextureFormat::Rgba16Float
}

struct Recipe<'a> {
    label: &'static str,
    module: &'a wgpu::ShaderModule,
    layout: &'a wgpu::PipelineLayout,
    vertex: &'static str,
    fragment: &'static str,
    buffer: Option<wgpu::VertexBufferLayout<'static>>,
    format: wgpu::TextureFormat,
    blend: bool,
}

impl Recipe<'_> {
    fn build(self, device: &wgpu::Device) -> wgpu::RenderPipeline {
        let topology = if self.buffer.is_some() {
            wgpu::PrimitiveTopology::TriangleStrip
        } else {
            wgpu::PrimitiveTopology::TriangleList
        };
        let blend = wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING;
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some(self.label),
            layout: Some(self.layout),
            vertex: wgpu::VertexState {
                module: self.module,
                entry_point: Some(self.vertex),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: self
                    .buffer
                    .map(|buffer| [Some(buffer)])
                    .as_ref()
                    .map_or(&[], |b| b),
            },
            primitive: wgpu::PrimitiveState {
                topology,
                ..wgpu::PrimitiveState::default()
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: self.module,
                entry_point: Some(self.fragment),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: self.format,
                    blend: self.blend.then_some(blend),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        })
    }
}

impl Pipelines {
    pub(crate) fn new(maker: &Maker, format: wgpu::TextureFormat) -> Self {
        let device = maker.device();
        let shapes = module(
            device,
            "shapes",
            &[
                include_str!("shaders/frame.wgsl"),
                include_str!("shaders/color.wgsl"),
                include_str!("shaders/geometry.wgsl"),
                include_str!("shaders/filter.wgsl"),
                include_str!("shaders/shapes.wgsl"),
            ],
        );
        let passes = module(
            device,
            "passes",
            &[
                include_str!("shaders/color.wgsl"),
                include_str!("shaders/filter.wgsl"),
                include_str!("shaders/passes.wgsl"),
            ],
        );
        let frame_layout = frame_layout(device);
        let shape_layout = layout(device, &[&frame_layout, maker.texture_layout()]);
        let region_layout = layout(device, &[maker.texture_layout()]);
        let region = |label: &'static str, fragment: &'static str, blend: bool| {
            Recipe {
                label,
                module: &passes,
                layout: &region_layout,
                vertex: "region_vertex",
                fragment,
                buffer: Some(RegionRecord::LAYOUT),
                format: LIGHT_FORMAT,
                blend,
            }
            .build(device)
        };
        Self {
            shapes: Recipe {
                label: "shapes",
                module: &shapes,
                layout: &shape_layout,
                vertex: "shape_vertex",
                fragment: "shape_fragment",
                buffer: Some(Instance::LAYOUT),
                format: canvas_format(format),
                blend: true,
            }
            .build(device),
            gather: region("gather", "gather_fragment", true),
            reduce: region("reduce", "reduce_fragment", false),
            enlarge: region("enlarge", "enlarge_fragment", false),
            copy: Recipe {
                label: "copy",
                module: &passes,
                layout: &region_layout,
                vertex: "full_vertex",
                fragment: if stores_light(format) {
                    "copy_light_fragment"
                } else {
                    "copy_encoded_fragment"
                },
                buffer: None,
                format,
                blend: false,
            }
            .build(device),
            frame_layout,
            region_layout,
            passes,
            reductions: HashMap::new(),
        }
    }

    /// The pipeline that halves pictures of a format, made when first needed.
    pub(crate) fn reduction(
        &mut self,
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
    ) -> &wgpu::RenderPipeline {
        self.reductions.entry(format).or_insert_with(|| {
            Recipe {
                label: "reduce picture",
                module: &self.passes,
                layout: &self.region_layout,
                vertex: "full_vertex",
                fragment: "mip_fragment",
                buffer: None,
                format,
                blend: false,
            }
            .build(device)
        })
    }
}

fn module(device: &wgpu::Device, label: &str, parts: &[&str]) -> wgpu::ShaderModule {
    device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some(label),
        source: wgpu::ShaderSource::Wgsl(parts.concat().into()),
    })
}

fn layout(device: &wgpu::Device, groups: &[&wgpu::BindGroupLayout]) -> wgpu::PipelineLayout {
    let groups: Vec<Option<&wgpu::BindGroupLayout>> = groups.iter().copied().map(Some).collect();
    device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: None,
        bind_group_layouts: &groups,
        immediate_size: 0,
    })
}

fn frame_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    let buffer = |binding: u32, visibility, ty, size: usize| wgpu::BindGroupLayoutEntry {
        binding,
        visibility,
        ty: wgpu::BindingType::Buffer {
            ty,
            has_dynamic_offset: false,
            min_binding_size: wgpu::BufferSize::new(size as u64),
        },
        count: None,
    };
    let list = |binding: u32, size: usize| {
        let ty = wgpu::BufferBindingType::Storage { read_only: true };
        buffer(binding, wgpu::ShaderStages::FRAGMENT, ty, size)
    };
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("frame"),
        entries: &[
            buffer(
                0,
                wgpu::ShaderStages::VERTEX,
                wgpu::BufferBindingType::Uniform,
                size_of::<FrameRecord>(),
            ),
            list(1, size_of::<ClipRecord>()),
            list(2, size_of::<StopRecord>()),
            list(3, size_of::<[f32; 4]>()),
            texture_entry(4),
            texture_entry(5),
            wgpu::BindGroupLayoutEntry {
                binding: 6,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
        ],
    })
}
