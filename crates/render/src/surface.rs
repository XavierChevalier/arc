//! The part of a window that receives frames.

use crate::gpu::{Gpu, GpuError};
use std::fmt;
use std::sync::Arc;
use wgpu::rwh::{HasDisplayHandle, HasWindowHandle};

/// A window as the platform crate knows it.
pub trait WindowHandle: HasWindowHandle + HasDisplayHandle + Send + Sync + 'static {}

impl<W: HasWindowHandle + HasDisplayHandle + Send + Sync + 'static> WindowHandle for W {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SurfaceOptions {
    /// Lets the desktop show through where the scene is transparent, if the system can.
    pub transparent: bool,
    /// Waits for the screen: no tearing. Turned off to measure performance.
    pub vsync: bool,
}

impl Default for SurfaceOptions {
    fn default() -> Self {
        Self {
            transparent: false,
            vsync: true,
        }
    }
}

type CreateSurface = dyn Fn(&wgpu::Instance) -> Result<wgpu::Surface<'static>, GpuError>;

/// Creation, resizing and recovery of the surface of one window.
pub struct WindowSurface {
    // Dropped before the closure below, which may hold the last reference to the window.
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    options: SurfaceOptions,
    size: [u32; 2],
    needs_configuration: bool,
    create: Box<CreateSurface>,
}

impl fmt::Debug for WindowSurface {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("WindowSurface")
            .field("config", &self.config)
            .field("size", &self.size)
            .finish_non_exhaustive()
    }
}

/// A picture of the window, to draw to and then present.
#[derive(Debug)]
pub struct SurfaceFrame {
    texture: wgpu::SurfaceTexture,
    view: wgpu::TextureView,
    size: [u32; 2],
}

impl SurfaceFrame {
    pub fn view(&self) -> &wgpu::TextureView {
        &self.view
    }

    pub fn size(&self) -> [u32; 2] {
        self.size
    }

    pub fn present(self, gpu: &Gpu) {
        gpu.queue.present(self.texture);
    }
}

/// What to do with the answer of the system to a request for a frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Reaction {
    /// Try again at the next frame.
    Skip,
    Configure,
    Recreate,
}

impl WindowSurface {
    /// Opens the graphics device that suits a first window. `display` is the connection to the
    /// window system; `size` is in physical pixels.
    pub fn open<W: WindowHandle>(
        display: impl HasDisplayHandle + fmt::Debug + Send + Sync + 'static,
        window: Arc<W>,
        size: [u32; 2],
        options: SurfaceOptions,
    ) -> Result<(Gpu, Self), GpuError> {
        let descriptor =
            wgpu::InstanceDescriptor::new_with_display_handle_from_env(Box::new(display));
        let instance = wgpu::Instance::new(descriptor);
        let create = creator(window);
        let surface = create(&instance)?;
        let gpu = Gpu::for_surface(instance, &surface)?;
        let window = Self::configured(&gpu, surface, create, size, options)?;
        Ok((gpu, window))
    }

    /// The surface of another window on the same device.
    pub fn new<W: WindowHandle>(
        gpu: &Gpu,
        window: Arc<W>,
        size: [u32; 2],
        options: SurfaceOptions,
    ) -> Result<Self, GpuError> {
        let create = creator(window);
        let surface = create(&gpu.instance)?;
        Self::configured(gpu, surface, create, size, options)
    }

    fn configured(
        gpu: &Gpu,
        surface: wgpu::Surface<'static>,
        create: Box<CreateSurface>,
        size: [u32; 2],
        options: SurfaceOptions,
    ) -> Result<Self, GpuError> {
        let config = configuration(&surface.get_capabilities(&gpu.adapter), options)
            .ok_or_else(|| GpuError::NoSurface("no common pixel format".into()))?;
        Ok(Self {
            surface,
            config,
            options,
            size,
            needs_configuration: true,
            create,
        })
    }

    /// The format to build the renderer for.
    pub fn format(&self) -> wgpu::TextureFormat {
        self.config.format
    }

    /// Takes effect at the next frame, so that a storm of resize events costs nothing.
    pub fn resize(&mut self, size: [u32; 2]) {
        self.needs_configuration |= size != self.size;
        self.size = size;
    }

    /// The next picture to draw. `None` when there is nothing to draw to for now: hidden or
    /// empty window, or a surface that could not be recovered at once.
    pub fn frame(&mut self, gpu: &Gpu) -> Result<Option<SurfaceFrame>, GpuError> {
        if self.size.contains(&0) || gpu.lost().is_some() {
            return Ok(None);
        }
        // One attempt, then one after each kind of repair.
        for _ in 0..3 {
            if self.needs_configuration {
                self.configure(gpu);
            }
            match self.acquire() {
                Ok(frame) => return Ok(Some(frame)),
                Err(Reaction::Skip) => return Ok(None),
                Err(Reaction::Configure) => self.needs_configuration = true,
                Err(Reaction::Recreate) => {
                    self.surface = (self.create)(&gpu.instance)?;
                    let capabilities = self.surface.get_capabilities(&gpu.adapter);
                    let format = self.config.format;
                    self.config = configuration(&capabilities, self.options)
                        .filter(|config| config.format == format)
                        .ok_or_else(|| GpuError::NoSurface("its format changed".into()))?;
                    self.needs_configuration = true;
                }
            }
        }
        Ok(None)
    }

    fn configure(&mut self, gpu: &Gpu) {
        let largest = gpu.device.limits().max_texture_dimension_2d;
        [self.config.width, self.config.height] = self.size.map(|side| side.min(largest));
        self.surface.configure(&gpu.device, &self.config);
        self.needs_configuration = false;
    }

    fn acquire(&mut self) -> Result<SurfaceFrame, Reaction> {
        use wgpu::CurrentSurfaceTexture as Answer;
        let texture = match self.surface.get_current_texture() {
            Answer::Success(texture) => texture,
            Answer::Suboptimal(texture) => {
                // Good enough for this frame; better at the next one.
                self.needs_configuration = true;
                texture
            }
            Answer::Timeout | Answer::Occluded | Answer::Validation => return Err(Reaction::Skip),
            Answer::Outdated => return Err(Reaction::Configure),
            Answer::Lost => return Err(Reaction::Recreate),
        };
        Ok(SurfaceFrame {
            view: texture
                .texture
                .create_view(&wgpu::TextureViewDescriptor::default()),
            size: [self.config.width, self.config.height],
            texture,
        })
    }
}

fn creator<W: WindowHandle>(window: Arc<W>) -> Box<CreateSurface> {
    Box::new(move |instance| {
        instance
            .create_surface(Arc::clone(&window))
            .map_err(|error| GpuError::NoSurface(error.to_string()))
    })
}

fn configuration(
    capabilities: &wgpu::SurfaceCapabilities,
    options: SurfaceOptions,
) -> Option<wgpu::SurfaceConfiguration> {
    Some(wgpu::SurfaceConfiguration {
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        format: preferred_format(&capabilities.formats)?,
        color_space: wgpu::SurfaceColorSpace::Auto,
        width: 1,
        height: 1,
        present_mode: if options.vsync {
            wgpu::PresentMode::AutoVsync
        } else {
            wgpu::PresentMode::AutoNoVsync
        },
        // The least delay between the hand and the screen.
        desired_maximum_frame_latency: 1,
        alpha_mode: alpha_mode(&capabilities.alpha_modes, options.transparent),
        view_formats: Vec::new(),
    })
}

/// Eight bits holding encoded colours if possible: the renderer then draws straight to the window.
fn preferred_format(formats: &[wgpu::TextureFormat]) -> Option<wgpu::TextureFormat> {
    use wgpu::TextureFormat::{Bgra8Unorm, Rgba8Unorm};
    let has = |format: &wgpu::TextureFormat| formats.contains(format);
    [Bgra8Unorm, Rgba8Unorm]
        .into_iter()
        .find(has)
        .or_else(|| formats.first().copied())
}

fn alpha_mode(modes: &[wgpu::CompositeAlphaMode], transparent: bool) -> wgpu::CompositeAlphaMode {
    use wgpu::CompositeAlphaMode::{Auto, Inherit, Opaque, PostMultiplied, PreMultiplied};
    // Metal announces `PostMultiplied` but composes layers as premultiplied.
    let wanted: &[wgpu::CompositeAlphaMode] = if transparent {
        &[PreMultiplied, PostMultiplied, Inherit]
    } else {
        &[Opaque]
    };
    let supported = wanted.iter().find(|mode| modes.contains(mode));
    supported.copied().unwrap_or(Auto)
}

#[cfg(test)]
mod tests {
    use super::*;
    use wgpu::{CompositeAlphaMode, TextureFormat};

    #[test]
    fn encoded_formats_win_over_linear_ones() {
        let formats = [TextureFormat::Bgra8UnormSrgb, TextureFormat::Rgba8Unorm];
        assert_eq!(preferred_format(&formats), Some(TextureFormat::Rgba8Unorm));
    }

    #[test]
    fn any_format_is_better_than_none() {
        let formats = [TextureFormat::Bgra8UnormSrgb];
        assert_eq!(preferred_format(&formats), Some(formats[0]));
        assert_eq!(preferred_format(&[]), None);
    }

    #[test]
    fn a_transparent_window_falls_back_to_what_the_system_has() {
        let modes = [CompositeAlphaMode::Opaque];
        assert_eq!(alpha_mode(&modes, true), CompositeAlphaMode::Auto);
        let modes = [
            CompositeAlphaMode::Opaque,
            CompositeAlphaMode::PreMultiplied,
        ];
        assert_eq!(alpha_mode(&modes, true), CompositeAlphaMode::PreMultiplied);
        assert_eq!(alpha_mode(&modes, false), CompositeAlphaMode::Opaque);
    }
}
