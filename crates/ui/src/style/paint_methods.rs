use super::{Align, Anchor, AnchorTarget, Prop, Side, Styled};
use crate::input::Cursor;
use crate::scene::{Border, Color, Corners, Fill, GradientStop, Rect, Shadow};

/// Looks that leave the layout alone.
#[expect(
    clippy::return_self_not_must_use,
    reason = "the types that implement it are marked instead"
)]
pub trait PaintStyle: Styled {
    /// A colour or a gradient behind the content.
    fn fill(self, fill: impl Into<Fill>) -> Self {
        self.with(Prop::Fill(fill.into()))
    }

    /// The same radius for the four corners.
    fn radius(self, radius: f32) -> Self {
        self.corners(Corners::all(radius))
    }

    fn corners(self, corners: Corners) -> Self {
        self.with(Prop::Corners(corners))
    }

    /// Drawn inside the edge, without taking room: leave some with padding.
    fn border(self, width: f32, color: Color) -> Self {
        self.with(Prop::Border(Border { width, color }))
    }

    fn shadow(self, shadow: Shadow) -> Self {
        self.with(Prop::Shadow(shadow))
    }

    /// Blurs what is behind, like frosted glass.
    fn backdrop_blur(self, radius: f32) -> Self {
        self.with(Prop::Backdrop(radius))
    }

    /// Film grain over the fill, from 0 to 1.
    fn grain(self, amount: f32) -> Self {
        self.with(Prop::Grain(amount))
    }

    /// Fades the element and its descendants as one picture.
    fn opacity(self, opacity: f32) -> Self {
        self.with(Prop::Opacity(opacity))
    }

    /// Scales the painted element around its origin; the layout does not change.
    fn scale(self, scale: f32) -> Self {
        self.with(Prop::Scale(scale))
    }

    /// Moves the painted element; the layout does not change.
    fn offset(self, x: f32, y: f32) -> Self {
        self.with(Prop::Offset([x, y]))
    }

    /// Fixed point of [`Self::scale`]: `(0.5, 0.5)` is the centre, `(0.0, 0.0)` the top left.
    fn transform_origin(self, x: f32, y: f32) -> Self {
        self.with(Prop::Origin([x, y]))
    }

    fn cursor(self, cursor: Cursor) -> Self {
        self.with(Prop::Cursor(cursor))
    }

    /// Paints the element above every lower layer, out of the clips of its ancestors. Layers nest:
    /// a menu inside a dialog is above the dialog.
    fn layer(self, layer: i16) -> Self {
        self.with(Prop::Layer(layer))
    }

    /// Floats next to the parent, flipped or shifted as needed to stay in the window.
    fn anchored(self, side: Side, align: Align, gap: f32) -> Self {
        self.with(Prop::Anchor(Anchor {
            target: AnchorTarget::Parent,
            side,
            align,
            gap,
        }))
    }

    /// Floats next to a rectangle of the window, such as where a click happened.
    fn anchored_to(self, target: Rect, side: Side, align: Align, gap: f32) -> Self {
        self.with(Prop::Anchor(Anchor {
            target: AnchorTarget::Rect(target),
            side,
            align,
            gap,
        }))
    }
}

impl<T: Styled> PaintStyle for T {}

/// A gradient along `angle` degrees, 0 pointing up, clockwise. Offsets go from 0 to 1.
pub fn linear_gradient(angle: f32, stops: impl IntoIterator<Item = (f32, Color)>) -> Fill {
    let stops = stops
        .into_iter()
        .map(|(offset, color)| GradientStop { offset, color })
        .collect();
    Fill::Linear { angle, stops }
}
