//! Turns the steps of a plan into passes.

use crate::buffers::FrameBuffers;
use crate::maker::Maker;
use crate::pictures::Pictures;
use crate::pipelines::{LIGHT_FORMAT, Pipelines};
use crate::plan::{BackdropStep, Plan, Step, level_size};
use crate::pool::{Canvas, Pool};
use solstice_ui::scene::TextureId;
use std::ops::Range;

/// What the steps read and never change.
pub(crate) struct Context<'a> {
    pub plan: &'a Plan,
    pub maker: &'a Maker,
    pub pipelines: &'a Pipelines,
    pub pictures: &'a Pictures,
    pub buffers: &'a FrameBuffers,
    pub frame_binding: &'a wgpu::BindGroup,
    /// Bound when a draw reads no picture.
    pub blank: &'a wgpu::BindGroup,
    pub target: &'a wgpu::TextureView,
    pub size: [u32; 2],
    pub canvas_format: wgpu::TextureFormat,
}

/// Something being painted: the frame, or a group inside it.
struct Level {
    /// `None` for the target itself.
    canvas: Option<Canvas>,
    is_cleared: bool,
}

pub(crate) struct Executor<'a> {
    context: Context<'a>,
    pool: &'a mut Pool,
    encoder: &'a mut wgpu::CommandEncoder,
    levels: Vec<Level>,
    /// The pass on the innermost level, kept open as long as possible.
    pass: Option<wgpu::RenderPass<'static>>,
    pub passes: u32,
    pub draws: u32,
}

impl<'a> Executor<'a> {
    pub(crate) fn new(
        context: Context<'a>,
        pool: &'a mut Pool,
        encoder: &'a mut wgpu::CommandEncoder,
    ) -> Self {
        Self {
            context,
            pool,
            encoder,
            levels: Vec::new(),
            pass: None,
            passes: 0,
            draws: 0,
        }
    }

    /// Paints the whole plan. With `aside`, the frame is painted on a canvas first and copied to
    /// the target at the end.
    pub(crate) fn run(&mut self, aside: bool) {
        let canvas = aside.then(|| self.take_canvas());
        self.levels.push(Level {
            canvas,
            is_cleared: false,
        });
        let plan = self.context.plan;
        for step in &plan.steps {
            match step {
                Step::Draw { instances, picture } => self.draw(instances.clone(), *picture),
                Step::OpenGroup => {
                    self.pass = None;
                    let canvas = Some(self.take_canvas());
                    self.levels.push(Level {
                        canvas,
                        is_cleared: false,
                    });
                }
                Step::CloseGroup { instance } => self.close_group(*instance),
                Step::Backdrop(step) => self.backdrop(step),
            }
        }
        // Even an empty scene wipes the previous frame.
        self.resume();
        self.pass = None;
        if let Some(canvas) = self.levels.pop().and_then(|level| level.canvas) {
            self.copy_to_target(&canvas);
            self.pool.give_back(canvas);
        }
    }

    fn take_canvas(&mut self) -> Canvas {
        let Context {
            maker,
            size,
            canvas_format,
            ..
        } = self.context;
        self.pool.take(maker, size, canvas_format)
    }

    /// The pass on the innermost level, opened if needed and ready to draw shapes.
    fn resume(&mut self) -> &mut wgpu::RenderPass<'static> {
        let pass = match self.pass.take() {
            Some(pass) => pass,
            None => self.open_pass(),
        };
        self.pass.insert(pass)
    }

    fn open_pass(&mut self) -> wgpu::RenderPass<'static> {
        let mut view = self.context.target;
        let mut load = CLEAR;
        if let Some(level) = self.levels.last_mut() {
            if std::mem::replace(&mut level.is_cleared, true) {
                load = wgpu::LoadOp::Load;
            }
            if let Some(canvas) = &level.canvas {
                view = &canvas.view;
            }
        }
        let mut pass = begin(self.encoder, "shapes", view, load);
        pass.set_pipeline(&self.context.pipelines.shapes);
        pass.set_vertex_buffer(0, self.context.buffers.instances());
        pass.set_bind_group(0, self.context.frame_binding, &[]);
        pass.set_bind_group(1, self.context.blank, &[]);
        self.passes += 1;
        pass
    }

    fn draw(&mut self, instances: Range<u32>, picture: Option<TextureId>) {
        let binding = picture.and_then(|id| self.context.pictures.binding(id));
        self.draw_bound(instances, binding.cloned().as_ref());
    }

    fn draw_bound(&mut self, instances: Range<u32>, picture: Option<&wgpu::BindGroup>) {
        self.draws += 1;
        let pass = self.resume();
        if let Some(binding) = picture {
            pass.set_bind_group(1, binding, &[]);
        }
        pass.draw(0..4, instances);
    }

    fn close_group(&mut self, instance: u32) {
        self.pass = None;
        if let Some(canvas) = self.levels.pop().and_then(|level| level.canvas) {
            self.draw_bound(instance..instance + 1, Some(&canvas.binding));
            self.pool.give_back(canvas);
        }
    }

    fn backdrop(&mut self, step: &BackdropStep) {
        self.pass = None;
        let mut pyramid: Vec<Canvas> = Vec::with_capacity(step.depth as usize);
        for level in 1..=step.depth {
            let size = level_size(self.context.size, level);
            pyramid.push(self.pool.take(self.context.maker, size, LIGHT_FORMAT));
        }
        let mut regions = step.regions.clone();
        self.gather(&step.sources, &mut regions, &pyramid[0]);
        let depth = pyramid.len();
        let pipelines = self.context.pipelines;
        for level in 1..depth {
            let (from, to) = (&pyramid[level - 1], &pyramid[level]);
            self.region_pass(&pipelines.reduce, from, to, regions.next());
        }
        for level in (1..depth).rev() {
            let (from, to) = (&pyramid[level], &pyramid[level - 1]);
            self.region_pass(&pipelines.enlarge, from, to, regions.next());
        }
        let instances = step.instance..step.instance + 1;
        self.draw_bound(instances, Some(&pyramid[0].binding));
        for canvas in pyramid {
            self.pool.give_back(canvas);
        }
    }

    /// Lays everything painted so far, groups included, on the first level of the pyramid.
    fn gather(&mut self, sources: &[usize], regions: &mut Range<u32>, to: &Canvas) {
        let mut pass = begin(self.encoder, "gather", &to.view, CLEAR);
        pass.set_pipeline(&self.context.pipelines.gather);
        pass.set_vertex_buffer(0, self.context.buffers.regions());
        for (source, region) in sources.iter().zip(regions) {
            let canvas = self.levels.get(*source).and_then(|l| l.canvas.as_ref());
            if let Some(canvas) = canvas {
                pass.set_bind_group(0, &canvas.binding, &[]);
                pass.draw(0..4, region..region + 1);
                self.draws += 1;
            }
        }
        self.passes += 1;
    }

    fn region_pass(
        &mut self,
        pipeline: &wgpu::RenderPipeline,
        from: &Canvas,
        to: &Canvas,
        region: Option<u32>,
    ) {
        let Some(region) = region else {
            return;
        };
        let mut pass = begin(self.encoder, "blur", &to.view, CLEAR);
        pass.set_pipeline(pipeline);
        pass.set_vertex_buffer(0, self.context.buffers.regions());
        pass.set_bind_group(0, &from.binding, &[]);
        pass.draw(0..4, region..region + 1);
        self.passes += 1;
        self.draws += 1;
    }

    fn copy_to_target(&mut self, canvas: &Canvas) {
        let mut pass = begin(self.encoder, "copy", self.context.target, CLEAR);
        pass.set_pipeline(&self.context.pipelines.copy);
        pass.set_bind_group(0, &canvas.binding, &[]);
        pass.draw(0..3, 0..1);
        self.passes += 1;
        self.draws += 1;
    }
}

const CLEAR: wgpu::LoadOp<wgpu::Color> = wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT);

fn begin(
    encoder: &mut wgpu::CommandEncoder,
    label: &str,
    view: &wgpu::TextureView,
    load: wgpu::LoadOp<wgpu::Color>,
) -> wgpu::RenderPass<'static> {
    encoder
        .begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some(label),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..wgpu::RenderPassDescriptor::default()
        })
        .forget_lifetime()
}
