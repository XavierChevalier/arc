use crate::atlas::{LiveAssets, Sprites};
use crate::buffers::FrameBuffers;
use crate::execute::{Context, Executor};
use crate::glyphs::GlyphSource;
use crate::gpu::Gpu;
use crate::maker::{Created, Maker, TextureSpec};
use crate::pictures::Pictures;
use crate::pipelines::{Pipelines, canvas_format};
use crate::plan::Plan;
use crate::pool::Pool;
use solstice_ui::scene::Scene;
use std::rc::Rc;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum RenderError {
    /// Nothing made from the device works any more. Open another [`Gpu`] and rebuild the
    /// renderer, the surfaces and the pictures.
    #[error("the graphics device was lost: {0}")]
    DeviceLost(String),
    /// The frame may be wrong or missing; the next one may well succeed.
    #[error("the graphics device reported an error: {0}")]
    Device(String),
}

/// Where a frame goes. A renderer serves any number of windows, one frame after the other.
#[derive(Clone, Copy, Debug)]
pub struct Target<'a> {
    /// In the format the renderer was made for.
    pub view: &'a wgpu::TextureView,
    /// In physical pixels.
    pub size: [u32; 2],
    /// Physical pixels per logical pixel.
    pub scale: f32,
}

/// What a frame cost.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FrameStats {
    pub instances: u32,
    pub draws: u32,
    pub passes: u32,
    /// Resources that did not exist before this frame. Zero once the renderer is warm.
    pub created: Created,
}

/// Draws display lists.
#[derive(Debug)]
pub struct Renderer {
    gpu: Gpu,
    format: wgpu::TextureFormat,
    maker: Rc<Maker>,
    pipelines: Pipelines,
    pictures: Pictures,
    sprites: Sprites,
    buffers: FrameBuffers,
    pool: Pool,
    plan: Plan,
    blank: wgpu::BindGroup,
}

impl Renderer {
    /// A renderer for targets of `format`.
    pub fn new(gpu: &Gpu, format: wgpu::TextureFormat) -> Self {
        let maker = Rc::new(Maker::new(gpu.device.clone()));
        let blank = maker.texture(&TextureSpec {
            label: "blank",
            size: [1, 1],
            format: wgpu::TextureFormat::Rgba8Unorm,
            levels: 1,
            usage: wgpu::TextureUsages::empty(),
        });
        let blank = blank.create_view(&wgpu::TextureViewDescriptor::default());
        Self {
            format,
            pipelines: Pipelines::new(&maker, format),
            pictures: Pictures::new(Rc::clone(&maker), gpu.queue.clone()),
            sprites: Sprites::new(&maker),
            buffers: FrameBuffers::new(&maker),
            pool: Pool::default(),
            plan: Plan::default(),
            blank: maker.bind_texture(&blank),
            maker,
            gpu: gpu.clone(),
        }
    }

    /// The pictures that scenes may name.
    pub fn pictures(&mut self) -> &mut Pictures {
        &mut self.pictures
    }

    /// Draws `scene` over the whole target, which is left transparent where nothing is painted.
    /// `glyphs` gives access to the fonts that shaped the text.
    pub fn render(
        &mut self,
        scene: &Scene,
        target: &Target<'_>,
        glyphs: &mut dyn GlyphSource,
    ) -> Result<FrameStats, RenderError> {
        self.check()?;
        if target.size.contains(&0) {
            return Ok(FrameStats::default());
        }
        let before = self.maker.created();
        self.build_plan(scene, target, glyphs);
        let mut encoder =
            (self.gpu.device).create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        let reductions =
            self.pictures
                .reduce(&self.plan.reduced, &mut self.pipelines, &mut encoder);
        self.buffers
            .upload(&self.plan, target.size, &mut encoder, &self.maker);
        let (passes, draws) = self.execute(target, &mut encoder);
        self.gpu.queue.submit([encoder.finish()]);
        self.buffers.recall();
        self.pool.end_frame();
        self.check()?;
        let after = self.maker.created();
        Ok(FrameStats {
            instances: self.plan.instances.len() as u32,
            draws: draws + reductions,
            passes: passes + reductions,
            created: Created {
                textures: after.textures - before.textures,
                buffers: after.buffers - before.buffers,
                bind_groups: after.bind_groups - before.bind_groups,
            },
        })
    }

    fn build_plan(&mut self, scene: &Scene, target: &Target<'_>, glyphs: &mut dyn GlyphSource) {
        self.sprites.begin_frame();
        let pictures = &self.pictures;
        let mut assets = LiveAssets {
            sprites: &mut self.sprites,
            glyphs,
            maker: &self.maker,
            queue: &self.gpu.queue,
            picture_size: &|id| pictures.size(id),
        };
        self.plan
            .build(scene, target.size, target.scale, &mut assets);
    }

    fn execute(&mut self, target: &Target<'_>, encoder: &mut wgpu::CommandEncoder) -> (u32, u32) {
        let frame_binding = self
            .buffers
            .bind(&self.sprites, &self.pipelines, &self.maker);
        let canvas_format = canvas_format(self.format);
        // A window cannot be read back, and may decode what it stores: only paint straight to it
        // when neither matters.
        let aside = canvas_format != self.format || self.plan.reads_frame();
        let context = Context {
            plan: &self.plan,
            maker: &self.maker,
            pipelines: &self.pipelines,
            pictures: &self.pictures,
            buffers: &self.buffers,
            frame_binding: &frame_binding,
            blank: &self.blank,
            target: target.view,
            size: target.size,
            canvas_format,
        };
        let mut executor = Executor::new(context, &mut self.pool, encoder);
        executor.run(aside);
        (executor.passes, executor.draws)
    }

    fn check(&self) -> Result<(), RenderError> {
        if let Some(reason) = self.gpu.health.lost() {
            return Err(RenderError::DeviceLost(reason));
        }
        match self.gpu.health.take_error() {
            Some(error) => Err(RenderError::Device(error)),
            None => Ok(()),
        }
    }
}
