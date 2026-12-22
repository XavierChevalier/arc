//! The outcome of resolving properties: plain values the other modules read.

use super::{Edges, Length};
use crate::input::Cursor;
use crate::scene::{Border, Color, Corners, Fill, Rect, Shadow};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Direction {
    #[default]
    Row,
    Column,
}

/// Where the content of an element may go beyond its edges.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScrollAxis {
    Vertical,
    Horizontal,
    Both,
}

/// Placement across the direction of the container.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Align {
    Start,
    Center,
    End,
    #[default]
    Stretch,
    /// On the first line of text.
    Baseline,
}

/// Placement along the direction of the container.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Justify {
    #[default]
    Start,
    Center,
    End,
    SpaceBetween,
    SpaceAround,
    SpaceEvenly,
}

#[derive(Clone, Copy, Debug, PartialEq)]
#[expect(clippy::struct_excessive_bools, reason = "independent switches")]
pub(crate) struct BoxStyle {
    pub direction: Direction,
    pub wrap: bool,
    pub gap_x: f32,
    pub gap_y: f32,
    pub align_items: Align,
    pub align_lines: Align,
    pub justify: Justify,
    pub align_self: Option<Align>,
    pub grow: f32,
    pub shrink: f32,
    pub basis: Length,
    pub width: Length,
    pub height: Length,
    pub min_width: Length,
    pub min_height: Length,
    pub max_width: Length,
    pub max_height: Length,
    pub aspect_ratio: Option<f32>,
    pub padding: Edges<f32>,
    pub margin: Edges<Length>,
    /// Taken out of the flow and placed with `inset` in its parent.
    pub absolute: bool,
    pub inset: Edges<Length>,
    /// Content is cut at the edge, so it does not impose a minimum size.
    pub clip: bool,
    pub scroll: Option<ScrollAxis>,
    /// Stays in sight while its parent scrolls.
    pub sticky: bool,
    /// An anchored element takes the size of its content, not of its parent.
    pub anchored: bool,
}

impl BoxStyle {
    /// Whether the content may be longer than the element in the direction of its children.
    pub(crate) fn scrolls_children(&self) -> bool {
        match self.direction {
            Direction::Row => self.scrolls_x(),
            Direction::Column => self.scrolls_y(),
        }
    }

    pub(crate) fn scrolls_x(&self) -> bool {
        matches!(self.scroll, Some(ScrollAxis::Horizontal | ScrollAxis::Both))
    }

    pub(crate) fn scrolls_y(&self) -> bool {
        matches!(self.scroll, Some(ScrollAxis::Vertical | ScrollAxis::Both))
    }
}

impl Default for BoxStyle {
    fn default() -> Self {
        Self {
            direction: Direction::Row,
            wrap: false,
            gap_x: 0.0,
            gap_y: 0.0,
            align_items: Align::Stretch,
            align_lines: Align::Start,
            justify: Justify::Start,
            align_self: None,
            grow: 0.0,
            shrink: 1.0,
            basis: Length::Auto,
            width: Length::Auto,
            height: Length::Auto,
            min_width: Length::Auto,
            min_height: Length::Auto,
            max_width: Length::Auto,
            max_height: Length::Auto,
            aspect_ratio: None,
            padding: Edges::all(0.0),
            margin: Edges::all(Length::Px(0.0)),
            absolute: false,
            inset: Edges::all(Length::Auto),
            clip: false,
            scroll: None,
            sticky: false,
            anchored: false,
        }
    }
}

/// Where a floating element hangs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Anchor {
    pub target: AnchorTarget,
    pub side: Side,
    /// Placement along the side; `Stretch` and `Baseline` behave as `Start`.
    pub align: Align,
    pub gap: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum AnchorTarget {
    Parent,
    /// A rectangle in window coordinates; an empty one is a point.
    Rect(Rect),
}

/// The preferred side of the target. The opposite side is used when there is more room there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Above,
    Below,
    Left,
    Right,
}

/// Everything that does not move other elements.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Look {
    pub fill: Option<Fill>,
    pub corners: Corners,
    pub border: Option<Border>,
    pub shadow: Option<Shadow>,
    /// Radius of the blur of what is behind.
    pub backdrop: f32,
    pub grain: f32,
    pub opacity: f32,
    pub scale: f32,
    pub offset: [f32; 2],
    /// Fixed point of the scale, as a fraction of the size.
    pub origin: [f32; 2],
    pub cursor: Option<Cursor>,
    /// Painted above everything of a lower layer, out of the clips of its ancestors.
    pub layer: Option<i16>,
    pub anchor: Option<Anchor>,
}

impl Default for Look {
    fn default() -> Self {
        Self {
            fill: None,
            corners: Corners::default(),
            border: None,
            shadow: None,
            backdrop: 0.0,
            grain: 0.0,
            opacity: 1.0,
            scale: 1.0,
            offset: [0.0; 2],
            origin: [0.5; 2],
            cursor: None,
            layer: None,
            anchor: None,
        }
    }
}

impl Look {
    /// Whether the element leaves a mark of its own, apart from its content.
    pub(crate) fn paints(&self) -> bool {
        self.fill.is_some()
            || self.border.is_some()
            || self.shadow.is_some()
            || self.backdrop > 0.0
            || self.grain > 0.0
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Family {
    #[default]
    Sans,
    Mono,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum TextAlign {
    #[default]
    Start,
    Center,
    End,
}

/// What happens to text wider than its box.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum LineMode {
    /// As many lines as needed.
    #[default]
    Wrap,
    /// One line that may stick out.
    Single,
    /// At most this many lines, the last one ending with an ellipsis.
    Clamp(u16),
    /// One line keeping both ends, for addresses and file names.
    Middle,
    /// One line keeping its end, for names of sites.
    Start,
}

/// Inherited by descendants, unlike the rest.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Type {
    pub color: Color,
    pub size: f32,
    pub line_height: f32,
    /// From 100 to 900.
    pub weight: u16,
    pub family: Family,
    pub align: TextAlign,
    pub lines: LineMode,
}

impl Type {
    #[expect(clippy::float_cmp, reason = "one is a copy of the other, or not")]
    pub(crate) fn same_size(&self, other: &Self) -> bool {
        self.size == other.size && self.line_height == other.line_height
    }
}

impl Default for Type {
    fn default() -> Self {
        Self {
            color: Color::BLACK,
            size: 13.0,
            line_height: 18.0,
            weight: 400,
            family: Family::Sans,
            align: TextAlign::Start,
            lines: LineMode::Wrap,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Style {
    pub layout: BoxStyle,
    pub look: Look,
    pub text: Type,
}
