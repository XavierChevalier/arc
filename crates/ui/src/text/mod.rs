//! Text: fonts, shaping and the cache that makes shaping rare.

mod cache;
mod caret;
mod fallback;
mod fonts;
mod paragraph;
mod shaping;

pub(crate) use cache::{Request, TextEngine};
pub(crate) use caret::CaretMap;
pub use fonts::Fonts;
pub(crate) use paragraph::{Line, Paragraph};
