//! The look of a space: one to three colours blended behind the sidebar.
//!
//! A [`SpaceTheme`] is what the user chooses and what is saved. A [`Palette`] is what gets
//! painted: every colour of the interface, computed so that text stays readable on that sky.

mod blend;
pub mod brand;
mod color;
mod contrast;
mod oklab;
mod palette;
mod picker;
mod presets;
mod sky;
mod space_theme;

pub use color::{InvalidColor, Rgb};
pub use contrast::{Backdrop, readable};
pub use oklab::{Oklab, Oklch};
pub use palette::{Palette, Signals, TextColors, Tint};
pub use picker::{WheelPosition, companion};
pub use presets::{PRESETS, Preset};
pub use sky::Sky;
pub use space_theme::{Appearance, InvalidTheme, MAX_COLORS, Scheme, SpaceTheme};
