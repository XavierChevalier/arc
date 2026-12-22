use super::FieldText;
use crate::motion::Motion;
use crate::scene::{Color, Rect, Scene, TextureId};
use std::borrow::Cow;
use std::fmt;
use std::ops::Range;

/// Emphasis of a part of a text, such as what matches a search.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Highlight {
    pub color: Option<Color>,
    /// From 100 to 900.
    pub weight: Option<u16>,
    pub background: Option<Color>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct TextContent {
    pub text: Cow<'static, str>,
    /// In order, without overlap.
    pub highlights: Vec<(Range<usize>, Highlight)>,
    /// The highlights that change the weight: the only ones that count for the layout.
    pub bold: Vec<(Range<usize>, u16)>,
    /// On screen because the user asked for it, and nowhere else.
    pub confidential: bool,
}

type PaintFn = Box<dyn Fn(Rect, &mut Scene)>;

pub(crate) enum Content {
    /// Nothing of its own, only children.
    None,
    Text(TextContent),
    /// The text of a field, filled in once it is known who has the focus.
    Field(FieldText),
    Icon(&'static str),
    Picture {
        texture: TextureId,
        source: Rect,
    },
    /// A live page: a picture that receives raw input.
    Surface(u64),
    Custom(PaintFn),
    /// Free drawing of a number on its way to `goal`.
    Gauge(Gauge),
    /// Free drawing that depends on the time.
    Clock(ClockFn),
    /// Handed over to the tree of the next frame.
    Moved,
}

type GaugeFn = Box<dyn Fn(f32, Rect, &mut Scene)>;
type ClockFn = Box<dyn Fn(f64, Rect, &mut Scene)>;

pub(crate) struct Gauge {
    pub goal: f32,
    pub motion: Motion,
    /// The value for now.
    pub shown: f32,
    pub paint: GaugeFn,
}

impl Content {
    /// What is written in the element.
    pub(crate) fn text(&self) -> Option<&TextContent> {
        match self {
            Self::Text(content) => Some(content),
            Self::Field(field) => Some(&field.content),
            _ => None,
        }
    }

    /// Whether the layout of two contents is the same, whatever their colours.
    pub(crate) fn same_layout(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Moved, _) | (_, Self::Moved) => true,
            _ => match (self.text(), other.text()) {
                (Some(a), Some(b)) => a.text == b.text && a.bold == b.bold,
                // Only texts have a size of their own.
                (a, b) => a.is_none() && b.is_none(),
            },
        }
    }

    pub(crate) fn name(&self) -> &'static str {
        match self {
            Self::None => "box",
            Self::Text(_) => "text",
            Self::Field(_) => "field",
            Self::Icon(_) => "icon",
            Self::Picture { .. } => "picture",
            Self::Surface(_) => "surface",
            Self::Custom(_) | Self::Gauge(_) | Self::Clock(_) => "custom",
            Self::Moved => "moved",
        }
    }
}

impl fmt::Debug for Content {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Text(content) if content.confidential => f.write_str("text (confidential)"),
            Self::Text(content) => write!(f, "text {:?}", content.text),
            Self::Icon(name) => write!(f, "icon {name}"),
            Self::Surface(id) => write!(f, "surface {id}"),
            other => f.write_str(other.name()),
        }
    }
}
