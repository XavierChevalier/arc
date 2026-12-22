//! The contract between the toolkit and the renderer.
//!
//! Coordinates are logical pixels, origin at the top left of the window. Commands are painted in
//! order, each over the previous ones.

mod color;
mod shape;

pub use color::Color;
pub use shape::{Border, Corners, Fill, GradientStop, Rect, Shadow};

use std::sync::Arc;

/// Something the renderer draws by handle: the caller uploads it once and refers to it by id.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum TextureId {
    /// The live picture of a web page.
    Page(u64),
    /// A decoded image: favicon, capture, board asset.
    Image(u64),
}

/// A rounded rectangle with everything that usually comes with one.
#[derive(Clone, Debug, PartialEq)]
pub struct Quad {
    pub rect: Rect,
    pub corners: Corners,
    pub fill: Fill,
    pub border: Option<Border>,
    pub shadow: Option<Shadow>,
}

/// One glyph, rasterised by the renderer through its font system.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Glyph {
    pub key: cosmic_text::CacheKey,
    /// Pen position in physical pixels, already snapped to the grid.
    pub x: i32,
    pub y: i32,
}

/// A run of shaped text sharing one colour.
#[derive(Clone, Debug, PartialEq)]
pub struct GlyphRun {
    pub glyphs: Arc<[Glyph]>,
    pub color: Color,
}

/// A monochrome pictogram from the built-in set, tinted with `color`.
#[derive(Clone, Debug, PartialEq)]
pub struct Icon {
    pub name: &'static str,
    pub rect: Rect,
    pub color: Color,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Picture {
    pub texture: TextureId,
    pub rect: Rect,
    /// Part of the texture to show, in 0..=1 coordinates. Beyond 1, its last pixels go on.
    pub source: Rect,
    pub corners: Corners,
    pub opacity: f32,
}

/// A free-form stroke, used by boards.
#[derive(Clone, Debug, PartialEq)]
pub struct Stroke {
    pub points: Arc<[[f32; 2]]>,
    pub width: f32,
    pub color: Color,
}

/// Drawing state applied to a group of commands.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layer {
    /// Everything outside this rounded rectangle is cut. It is expressed around the layer: the
    /// scale and offset below move the content under it, not the clip itself, so that a scrolled
    /// area is one layer.
    pub clip: Option<(Rect, Corners)>,
    /// The group is flattened, then blended with this opacity.
    pub opacity: f32,
    /// Scale around `origin`, then offset.
    pub scale: f32,
    pub origin: [f32; 2],
    pub offset: [f32; 2],
}

impl Default for Layer {
    fn default() -> Self {
        Self {
            clip: None,
            opacity: 1.0,
            scale: 1.0,
            origin: [0.0; 2],
            offset: [0.0; 2],
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    Quad(Quad),
    Text(GlyphRun),
    Icon(Icon),
    Picture(Picture),
    Stroke(Stroke),
    /// Blurs what was painted so far inside the rounded rectangle (frosted glass).
    Backdrop {
        rect: Rect,
        corners: Corners,
        radius: f32,
    },
    /// Film grain over the rounded rectangle; `amount` goes from 0 to 1.
    Grain {
        rect: Rect,
        corners: Corners,
        amount: f32,
    },
    Push(Layer),
    Pop,
}

/// A whole frame.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Scene {
    pub commands: Vec<Command>,
}

impl Scene {
    pub fn push(&mut self, command: Command) {
        self.commands.push(command);
    }

    /// Paints `body` inside `layer`; pushes and pops always match.
    pub fn layer(&mut self, layer: Layer, body: impl FnOnce(&mut Self)) {
        self.commands.push(Command::Push(layer));
        body(self);
        self.commands.push(Command::Pop);
    }
}
