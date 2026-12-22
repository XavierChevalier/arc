//! wgpu renderer for display lists.
//!
//! [`Renderer`] draws a [`solstice_ui::scene::Scene`] to any texture: the picture of a window,
//! obtained from a [`WindowSurface`], or an image in memory, through [`Offscreen`]. Pages and
//! images are uploaded to [`Pictures`] and named by the scene. Glyphs come from the fonts of the
//! toolkit, lent at each frame as a [`GlyphSource`].
//!
//! Colours are composed encoded and premultiplied. Averages of light, such as blur and reduction,
//! are the exception.

mod atlas;
mod buffers;
mod execute;
mod glyphs;
mod gpu;
mod icons;
mod maker;
mod offscreen;
mod oklab;
mod pictures;
mod pipelines;
mod plan;
mod pool;
mod records;
mod renderer;
mod surface;

pub use glyphs::{FontGlyphs, GlyphContent, GlyphImage, GlyphSource, NoGlyphs};
pub use gpu::{AdapterChoice, Gpu, GpuError};
pub use icons::icon_names;
pub use maker::Created;
pub use offscreen::{Image, Offscreen};
pub use pictures::{Alpha, ChannelOrder, PictureError, Pictures, PixelRect, Pixels};
pub use renderer::{FrameStats, RenderError, Renderer, Target};
pub use surface::{SurfaceFrame, SurfaceOptions, WindowHandle, WindowSurface};
/// The graphics interface types that appear in this crate's own.
pub use wgpu;
