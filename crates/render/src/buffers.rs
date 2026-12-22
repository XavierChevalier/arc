//! What the processor sends to the graphics card at each frame.

use crate::atlas::Sprites;
use crate::maker::Maker;
use crate::pipelines::Pipelines;
use crate::plan::Plan;
use crate::records::FrameRecord;
use wgpu::util::StagingBelt;

/// Enough for a busy window in one piece.
const STAGING_CHUNK: u64 = 1 << 20;

const SMALLEST: u64 = 1 << 12;

/// A buffer that only ever gets larger, so that it settles after a few frames.
#[derive(Debug)]
struct Growing {
    label: &'static str,
    usage: wgpu::BufferUsages,
    buffer: wgpu::Buffer,
}

impl Growing {
    fn new(maker: &Maker, label: &'static str, usage: wgpu::BufferUsages) -> Self {
        Self {
            label,
            usage,
            buffer: maker.buffer(label, SMALLEST, usage),
        }
    }

    /// Returns whether the buffer had to be replaced.
    fn write(
        &mut self,
        data: &[u8],
        maker: &Maker,
        belt: &mut StagingBelt,
        encoder: &mut wgpu::CommandEncoder,
    ) -> bool {
        let Some(size) = wgpu::BufferSize::new(data.len() as u64) else {
            return false;
        };
        let is_too_small = self.buffer.size() < size.get();
        if is_too_small {
            let room = size.get().next_power_of_two();
            self.buffer = maker.buffer(self.label, room, self.usage);
        }
        belt.write_buffer(encoder, &self.buffer, 0, size)
            .copy_from_slice(data);
        is_too_small
    }
}

#[derive(Debug)]
pub(crate) struct FrameBuffers {
    instances: Growing,
    regions: Growing,
    /// Frame, clips, gradient stops, stroke segments: in the order of their bindings.
    bound: [Growing; 4],
    belt: StagingBelt,
    binding: Option<wgpu::BindGroup>,
    /// Generation of the atlases in the bind group.
    atlases: u32,
}

impl FrameBuffers {
    pub(crate) fn new(maker: &Maker) -> Self {
        let vertices = |label| Growing::new(maker, label, wgpu::BufferUsages::VERTEX);
        let list = |label| Growing::new(maker, label, wgpu::BufferUsages::STORAGE);
        Self {
            instances: vertices("instances"),
            regions: vertices("regions"),
            bound: [
                Growing::new(maker, "frame", wgpu::BufferUsages::UNIFORM),
                list("clips"),
                list("stops"),
                list("segments"),
            ],
            belt: StagingBelt::new(maker.device().clone(), STAGING_CHUNK),
            binding: None,
            atlases: 0,
        }
    }

    /// Sends the plan, and returns the bind group giving shaders access to it.
    pub(crate) fn upload(
        &mut self,
        plan: &Plan,
        size: [u32; 2],
        encoder: &mut wgpu::CommandEncoder,
        maker: &Maker,
    ) {
        let frame = FrameRecord {
            size: size.map(|side| side as f32),
            unused: [0.0; 2],
        };
        let belt = &mut self.belt;
        let vertices: [(&mut Growing, &[u8]); 2] = [
            (&mut self.instances, bytemuck::cast_slice(&plan.instances)),
            (&mut self.regions, bytemuck::cast_slice(&plan.regions)),
        ];
        for (buffer, data) in vertices {
            buffer.write(data, maker, belt, encoder);
        }
        let bound: [&[u8]; 4] = [
            bytemuck::bytes_of(&frame),
            bytemuck::cast_slice(&plan.clips),
            bytemuck::cast_slice(&plan.stops),
            bytemuck::cast_slice(&plan.segments),
        ];
        for (buffer, data) in self.bound.iter_mut().zip(bound) {
            if buffer.write(data, maker, belt, encoder) {
                self.binding = None;
            }
        }
        belt.finish();
    }

    /// Takes the staging memory back once the frame is submitted.
    pub(crate) fn recall(&mut self) {
        self.belt.recall();
    }

    pub(crate) fn instances(&self) -> wgpu::BufferSlice<'_> {
        self.instances.buffer.slice(..)
    }

    pub(crate) fn regions(&self) -> wgpu::BufferSlice<'_> {
        self.regions.buffer.slice(..)
    }

    /// The buffers and atlases, as the shapes read them. Made again only when one was replaced.
    pub(crate) fn bind(
        &mut self,
        sprites: &Sprites,
        pipelines: &Pipelines,
        maker: &Maker,
    ) -> wgpu::BindGroup {
        if self.atlases != sprites.generation() {
            self.atlases = sprites.generation();
            self.binding = None;
        }
        let bound = &self.bound;
        self.binding
            .get_or_insert_with(|| {
                let [frame, clips, stops, segments] = bound
                    .each_ref()
                    .map(|growing| growing.buffer.as_entire_binding());
                maker.bind_group(
                    &pipelines.frame_layout,
                    &[
                        frame,
                        clips,
                        stops,
                        segments,
                        wgpu::BindingResource::TextureView(sprites.mask_view()),
                        wgpu::BindingResource::TextureView(sprites.emoji_view()),
                        wgpu::BindingResource::Sampler(maker.sampler()),
                    ],
                )
            })
            .clone()
    }
}
