use super::{Family, LineMode, Prop, Styled, TextAlign};
use crate::scene::Color;

/// Usual weights.
pub mod weight {
    pub const REGULAR: u16 = 400;
    pub const MEDIUM: u16 = 500;
    pub const SEMIBOLD: u16 = 600;
    pub const BOLD: u16 = 700;
}

/// Typography. These properties are inherited: set on a row, they apply to its texts and icons.
#[expect(
    clippy::return_self_not_must_use,
    reason = "the types that implement it are marked instead"
)]
pub trait TextStyle: Styled {
    /// Colour of texts and icons.
    fn color(self, color: Color) -> Self {
        self.with(Prop::Color(color))
    }

    /// Size of the letters and height of the lines.
    fn font(self, size: f32, line_height: f32) -> Self {
        self.with(Prop::FontSize(size))
            .with(Prop::LineHeight(line_height))
    }

    /// From 100 to 900; see [`weight`].
    fn weight(self, weight: u16) -> Self {
        self.with(Prop::Weight(weight))
    }

    /// Fixed-width letters.
    fn mono(self) -> Self {
        self.with(Prop::Family(Family::Mono))
    }

    fn text_align(self, align: TextAlign) -> Self {
        self.with(Prop::TextAlign(align))
    }

    /// One line, ending with an ellipsis when it does not fit.
    fn truncate(self) -> Self {
        self.max_lines(1)
    }

    /// One line with the ellipsis in the middle, to keep both ends of an address.
    fn truncate_middle(self) -> Self {
        self.with(Prop::Lines(LineMode::Middle))
    }

    /// One line with the ellipsis at its start: whoever owns the name of a site owns its end, and
    /// writes what they want before.
    fn truncate_start(self) -> Self {
        self.with(Prop::Lines(LineMode::Start))
    }

    /// At most this many lines, the last one ending with an ellipsis when it does not fit.
    fn max_lines(self, lines: u16) -> Self {
        self.with(Prop::Lines(LineMode::Clamp(lines.max(1))))
    }

    /// One line that keeps its width.
    fn single_line(self) -> Self {
        self.with(Prop::Lines(LineMode::Single))
    }
}

impl<T: Styled> TextStyle for T {}
