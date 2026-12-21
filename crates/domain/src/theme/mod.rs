//! The look of a space: one to three colours blended behind the sidebar.

mod color;

pub use color::{InvalidColor, Rgb};

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Appearance {
    #[default]
    Auto,
    Light,
    Dark,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SpaceTheme {
    /// One to three colours.
    pub colors: Vec<Rgb>,
    /// Direction of the gradient, in degrees.
    pub angle: f32,
    /// 0 (faint wash) to 1 (full colour).
    pub intensity: f32,
    /// 0 (smooth) to 1 (film grain).
    pub grain: f32,
    pub appearance: Appearance,
}
