use crate::maker::Maker;

/// Smaller versions of a picture, each half the size of the one before.
#[derive(Debug)]
pub(super) struct Levels {
    /// For each level but the first: what to read, and where to write.
    steps: Vec<(wgpu::BindGroup, wgpu::TextureView)>,
    is_stale: bool,
}

impl Levels {
    pub(super) fn new(maker: &Maker, texture: &wgpu::Texture) -> Self {
        let view = |level: u32| {
            texture.create_view(&wgpu::TextureViewDescriptor {
                base_mip_level: level,
                mip_level_count: Some(1),
                ..wgpu::TextureViewDescriptor::default()
            })
        };
        Self {
            steps: (1..texture.mip_level_count())
                .map(|level| (maker.bind_texture(&view(level - 1)), view(level)))
                .collect(),
            is_stale: true,
        }
    }

    pub(super) fn is_missing(&self) -> bool {
        self.steps.is_empty()
    }

    pub(super) fn mark_stale(&mut self) {
        self.is_stale = true;
    }

    /// Redraws the levels if the picture changed. Returns the number of passes added.
    pub(super) fn refresh(
        &mut self,
        pipeline: &wgpu::RenderPipeline,
        encoder: &mut wgpu::CommandEncoder,
    ) -> u32 {
        if !std::mem::take(&mut self.is_stale) {
            return 0;
        }
        for (source, target) in &self.steps {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("reduce picture"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..wgpu::RenderPassDescriptor::default()
            });
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, source, &[]);
            pass.draw(0..3, 0..1);
        }
        self.steps.len() as u32
    }
}
