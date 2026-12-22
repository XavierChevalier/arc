//! One graphics device and one renderer for every window.

use crate::host::HostError;
use solstice_render::{
    FontGlyphs, Gpu, GpuError, Pictures, RenderError, Renderer, SurfaceFrame, SurfaceOptions,
    Target, WindowSurface,
};
use solstice_ui::Fonts;
use solstice_ui::scene::Scene;
use std::fmt;
use std::sync::Arc;
use winit::event_loop::OwnedDisplayHandle;
use winit::window::Window;

/// Our frame has rounded corners where the system does not draw one.
const OPTIONS: SurfaceOptions = SurfaceOptions {
    transparent: cfg!(target_os = "linux"),
    vsync: true,
};

pub(super) struct Graphics {
    gpu: Gpu,
    renderer: Renderer,
    scaler: cosmic_text::SwashCache,
}

impl fmt::Debug for Graphics {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Graphics")
            .field("gpu", &self.gpu)
            .finish_non_exhaustive()
    }
}

impl Graphics {
    /// Opens the device that suits a window.
    pub(super) fn open(
        display: OwnedDisplayHandle,
        window: &Arc<Window>,
    ) -> Result<(Self, WindowSurface), GpuError> {
        let window = Arc::clone(window);
        let size = size_of(&window);
        let (gpu, surface) = WindowSurface::open(display, window, size, OPTIONS)?;
        tracing::info!(device = gpu.description(), "graphics are ready");
        let graphics = Self {
            renderer: Renderer::new(&gpu, surface.format()),
            gpu,
            scaler: cosmic_text::SwashCache::new(),
        };
        Ok((graphics, surface))
    }

    /// The surface of one more window.
    pub(super) fn surface(&self, window: &Arc<Window>) -> Result<WindowSurface, GpuError> {
        let window = Arc::clone(window);
        let size = size_of(&window);
        WindowSurface::new(&self.gpu, window, size, OPTIONS)
    }

    pub(super) fn is_lost(&self) -> bool {
        self.gpu.lost().is_some()
    }

    pub(super) fn pictures(&mut self) -> &mut Pictures {
        self.renderer.pictures()
    }

    /// The next picture of a window, if the system has one to fill.
    pub(super) fn frame(
        &self,
        surface: &mut WindowSurface,
    ) -> Result<Option<SurfaceFrame>, GpuError> {
        surface.frame(&self.gpu)
    }

    /// Fills a picture and shows it.
    pub(super) fn draw(
        &mut self,
        frame: SurfaceFrame,
        scene: &Scene,
        scale: f32,
        fonts: &Fonts,
    ) -> Result<(), RenderError> {
        let target = Target {
            view: frame.view(),
            size: frame.size(),
            scale,
        };
        let (renderer, scaler) = (&mut self.renderer, &mut self.scaler);
        fonts.with_font_system(|fonts| {
            let mut glyphs = FontGlyphs { fonts, scaler };
            renderer.render(scene, &target, &mut glyphs)
        })?;
        frame.present(&self.gpu);
        Ok(())
    }
}

fn size_of(window: &Window) -> [u32; 2] {
    window.inner_size().into()
}

impl From<GpuError> for HostError {
    fn from(error: GpuError) -> Self {
        Self::Graphics(error.to_string())
    }
}
