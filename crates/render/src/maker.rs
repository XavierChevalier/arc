use std::cell::Cell;

/// Graphics resources created since the start.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Created {
    pub textures: u64,
    pub buffers: u64,
    pub bind_groups: u64,
}

/// The only place where the renderer creates textures, buffers and bind groups, so that a frame
/// can prove that it created none.
#[derive(Debug)]
pub(crate) struct Maker {
    device: wgpu::Device,
    created: Cell<Created>,
    /// One texture and its sampler: the layout shared by every pass that reads a picture.
    texture_layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
}

impl Maker {
    pub(crate) fn new(device: wgpu::Device) -> Self {
        let texture_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("texture"),
            entries: &[
                texture_entry(0),
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("smooth"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..wgpu::SamplerDescriptor::default()
        });
        Self {
            device,
            created: Cell::default(),
            texture_layout,
            sampler,
        }
    }

    pub(crate) fn device(&self) -> &wgpu::Device {
        &self.device
    }

    pub(crate) fn sampler(&self) -> &wgpu::Sampler {
        &self.sampler
    }

    pub(crate) fn texture_layout(&self) -> &wgpu::BindGroupLayout {
        &self.texture_layout
    }

    pub(crate) fn created(&self) -> Created {
        self.created.get()
    }

    pub(crate) fn texture(&self, texture: &TextureSpec) -> wgpu::Texture {
        self.count(|created| created.textures += 1);
        self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some(texture.label),
            size: extent(texture.size),
            mip_level_count: texture.levels,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: texture.format,
            usage: texture.usage | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        })
    }

    pub(crate) fn buffer(&self, label: &str, size: u64, usage: wgpu::BufferUsages) -> wgpu::Buffer {
        self.count(|created| created.buffers += 1);
        self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(label),
            size,
            usage: usage | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    }

    pub(crate) fn bind_group(
        &self,
        layout: &wgpu::BindGroupLayout,
        resources: &[wgpu::BindingResource<'_>],
    ) -> wgpu::BindGroup {
        self.count(|created| created.bind_groups += 1);
        let entries: Vec<wgpu::BindGroupEntry<'_>> = (0..)
            .zip(resources)
            .map(|(binding, resource)| wgpu::BindGroupEntry {
                binding,
                resource: resource.clone(),
            })
            .collect();
        self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout,
            entries: &entries,
        })
    }

    /// Makes a texture readable by the passes.
    pub(crate) fn bind_texture(&self, view: &wgpu::TextureView) -> wgpu::BindGroup {
        self.bind_group(
            &self.texture_layout,
            &[
                wgpu::BindingResource::TextureView(view),
                wgpu::BindingResource::Sampler(&self.sampler),
            ],
        )
    }

    fn count(&self, add: impl FnOnce(&mut Created)) {
        let mut created = self.created.get();
        add(&mut created);
        self.created.set(created);
    }
}

pub(crate) struct TextureSpec {
    pub label: &'static str,
    pub size: [u32; 2],
    pub format: wgpu::TextureFormat,
    pub levels: u32,
    pub usage: wgpu::TextureUsages,
}

pub(crate) fn texture_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    }
}

pub(crate) fn extent([width, height]: [u32; 2]) -> wgpu::Extent3d {
    wgpu::Extent3d {
        width,
        height,
        depth_or_array_layers: 1,
    }
}
