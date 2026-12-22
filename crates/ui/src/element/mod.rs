//! The tree a view returns.

mod adjust;
mod content;
mod events;
mod field;
mod form;
mod handlers;
mod interaction;
mod key;
mod list;
mod motion;
mod popup;
mod semantics;
mod semantics_methods;
mod transfer;

pub(crate) use adjust::Adjust;
pub use adjust::Adjustable;
pub use content::Highlight;
pub(crate) use content::{Content, Gauge, TextContent};
pub use events::{Click, Drag, DragPhase, FileDrop, Swipe, Wheel};
pub(crate) use field::{Field, FieldText};
pub use field::{TextField, text_field};
pub use form::Entries;
pub(crate) use form::Send;
pub(crate) use handlers::{Handlers, Linger, Reaction};
pub use key::{ElementId, ElementKey};
pub(crate) use list::List;
pub use list::{Rows, virtual_list};
pub use motion::Presence;
pub(crate) use motion::{Arrival, Choreography, fade_along};
pub use popup::ArrowKeys;
pub(crate) use popup::{ArrowAxis, Opening, Popup};
pub(crate) use semantics::{Semantics, named_by_content};
pub use transfer::{Carried, Spot, Throw};
pub(crate) use transfer::{LetGo, Transfer};

use crate::motion::Motion;
use crate::scene::{Rect, Scene, TextureId};
use crate::style::{Align, Direction, LayoutStyle, Prop, Refinement, State, StateStyles, Styled};
use std::borrow::Cow;
use std::fmt;
use std::ops::Range;

/// A piece of interface: what it looks like, what it contains and what it says when used.
///
/// An element is a plain value built by a view and given to [`Ui::frame`](crate::Ui::frame). It
/// has no state: hover, focus and animations are kept by the [`Ui`](crate::Ui) under the identity
/// of the element (see [`ElementKey`]).
#[must_use = "an element shows up only if the view returns it"]
pub struct Element<M> {
    /// Known in advance only for an element of a previous frame.
    pub(crate) id: Option<ElementId>,
    pub(crate) key: Option<ElementKey>,
    pub(crate) content: Content,
    pub(crate) props: Vec<Prop>,
    pub(crate) states: StateStyles,
    pub(crate) handlers: Option<Box<Handlers<M>>>,
    pub(crate) semantics: Option<Box<Semantics>>,
    pub(crate) tooltip: Option<Cow<'static, str>>,
    pub(crate) flags: Flags,
    pub(crate) motion: Option<Box<Choreography>>,
    pub(crate) list: Option<Box<List<M>>>,
    pub(crate) field: Option<Box<Field<M>>>,
    pub(crate) popups: Vec<Popup<M>>,
    pub(crate) children: Vec<Element<M>>,
}

/// Switches of an element that are neither style nor messages.
#[derive(Clone, Copy, Debug, Default)]
#[expect(clippy::struct_excessive_bools, reason = "independent switches")]
pub(crate) struct Flags {
    pub disabled: bool,
    pub selected: bool,
    pub focusable: bool,
    /// Left out of the Tab order although it can have the focus.
    pub skip_tab: bool,
    pub autofocus: bool,
    pub focus_trap: bool,
    pub ignore_pointer: bool,
    pub hover_group: bool,
    /// To be scrolled into view as soon as this is set.
    pub revealed: bool,
    /// Closes the popups around when activated.
    pub dismisses: bool,
    pub focus_on_hover: bool,
    pub arrows: Option<ArrowKeys>,
    /// Opened by its parent, but apart from it for everything else.
    pub popup: bool,
    /// Has an open popup.
    pub open: bool,
    /// No longer in the view: shown until its exit is over.
    pub leaving: bool,
}

/// Children side by side, centred vertically.
pub fn row<M>() -> Element<M> {
    Element::new(Content::None)
        .direction(Direction::Row)
        .align(Align::Center)
}

/// Children one below the other, as wide as the column.
pub fn column<M>() -> Element<M> {
    Element::new(Content::None).direction(Direction::Column)
}

/// An invisible element that takes the free space.
pub fn spacer<M>() -> Element<M> {
    Element::new(Content::None).grow(1.0)
}

pub fn text<M>(text: impl Into<Cow<'static, str>>) -> Element<M> {
    Element::new(Content::Text(TextContent {
        text: text.into(),
        highlights: Vec::new(),
        bold: Vec::new(),
        confidential: false,
    }))
}

/// A pictogram of the built-in set, 20 pixels wide unless told otherwise, tinted with the text
/// colour.
pub fn icon<M>(name: &'static str) -> Element<M> {
    Element::new(Content::Icon(name)).square(20.0).shrink(0.0)
}

/// A decoded image. It has no size of its own.
pub fn picture<M>(texture: TextureId) -> Element<M> {
    let source = Rect::UNIT;
    Element::new(Content::Picture { texture, source }).shrink(0.0)
}

/// The live page `id`, painted from [`TextureId::Page`]. Raw input over it is not turned into
/// messages: it comes out as [`Passthrough`](crate::Passthrough) events in page coordinates.
pub fn page_surface<M>(id: u64) -> Element<M> {
    let mut element = Element::new(Content::Surface(id));
    element.flags.focusable = true;
    element
}

/// Free drawing. The closure receives the rectangle given by the layout, in window coordinates.
pub fn custom<M>(paint: impl Fn(Rect, &mut Scene) + 'static) -> Element<M> {
    Element::new(Content::Custom(Box::new(paint)))
}

/// Free drawing of a number that goes smoothly to its new value when the view changes it.
pub fn gauge<M>(
    value: f32,
    motion: impl Into<Motion>,
    paint: impl Fn(f32, Rect, &mut Scene) + 'static,
) -> Element<M> {
    Element::new(Content::Gauge(Gauge {
        goal: value,
        motion: motion.into(),
        shown: value,
        paint: Box::new(paint),
    }))
}

/// Free drawing that never stops moving, such as the wheel of a wait. The closure also receives the
/// milliseconds of the clock, which stands still for people who asked for less motion.
pub fn clockwork<M>(paint: impl Fn(f64, Rect, &mut Scene) + 'static) -> Element<M> {
    Element::new(Content::Clock(Box::new(paint)))
}

impl<M> Element<M> {
    pub(crate) fn new(content: Content) -> Self {
        Self {
            id: None,
            key: None,
            content,
            props: Vec::new(),
            states: StateStyles::default(),
            handlers: None,
            semantics: None,
            tooltip: None,
            flags: Flags::default(),
            motion: None,
            list: None,
            field: None,
            popups: Vec::new(),
            children: Vec::new(),
        }
    }

    /// Names the element among its siblings; see [`ElementKey`].
    pub fn key(mut self, key: impl Into<ElementKey>) -> Self {
        self.key = Some(key.into());
        self
    }

    pub fn child(mut self, child: impl Into<Self>) -> Self {
        self.children.push(child.into());
        self
    }

    /// Adds several children, or none: an `Option` works too.
    pub fn children<I>(mut self, children: I) -> Self
    where
        I: IntoIterator,
        I::Item: Into<Self>,
    {
        self.children.extend(children.into_iter().map(Into::into));
        self
    }

    /// Continues the chain only if `condition` holds.
    pub fn when(self, condition: bool, build: impl FnOnce(Self) -> Self) -> Self {
        if condition { build(self) } else { self }
    }

    /// Continues the chain with the value, if there is one.
    pub fn when_some<T>(self, value: Option<T>, build: impl FnOnce(Self, T) -> Self) -> Self {
        match value {
            Some(value) => build(self, value),
            None => self,
        }
    }

    /// Emphasises parts of a text, given in bytes, in order and without overlap. Does nothing on
    /// other elements.
    pub fn highlight(
        mut self,
        ranges: impl IntoIterator<Item = Range<usize>>,
        highlight: Highlight,
    ) -> Self {
        if let Content::Text(content) = &mut self.content {
            for range in ranges {
                if let Some(weight) = highlight.weight {
                    content.bold.push((range.clone(), weight));
                }
                content.highlights.push((range, highlight));
            }
        }
        self
    }

    /// Keeps the words of a text out of its `Debug` form, and so out of any log.
    pub fn confidential(mut self) -> Self {
        if let Content::Text(content) = &mut self.content {
            content.confidential = true;
        }
        self
    }

    /// Shows only a part of a picture, given in 0..=1 coordinates.
    pub fn crop(mut self, part: Rect) -> Self {
        if let Content::Picture { source, .. } = &mut self.content {
            *source = part;
        }
        self
    }

    /// The look while the pointer is over the element or its descendants.
    pub fn when_hovered(self, style: impl FnOnce(Refinement) -> Refinement) -> Self {
        self.in_state(State::Hovered, style)
    }

    /// The look while the pointer is over the closest ancestor marked with
    /// [`Self::hover_group`], or while the keyboard brings the focus inside it: a close button that
    /// shows up with its row.
    pub fn when_group_hovered(self, style: impl FnOnce(Refinement) -> Refinement) -> Self {
        self.in_state(State::GroupHovered, style)
    }

    /// The look while the primary button holds the element.
    pub fn when_pressed(self, style: impl FnOnce(Refinement) -> Refinement) -> Self {
        self.in_state(State::Pressed, style)
    }

    /// The look while the element has the keyboard focus.
    pub fn when_focused(self, style: impl FnOnce(Refinement) -> Refinement) -> Self {
        self.in_state(State::Focused, style)
    }

    /// The look while the element has the focus and the keyboard is in use: the focus ring.
    pub fn when_focus_visible(self, style: impl FnOnce(Refinement) -> Refinement) -> Self {
        self.in_state(State::FocusVisible, style)
    }

    pub fn when_disabled(self, style: impl FnOnce(Refinement) -> Refinement) -> Self {
        self.in_state(State::Disabled, style)
    }

    pub fn when_selected(self, style: impl FnOnce(Refinement) -> Refinement) -> Self {
        self.in_state(State::Selected, style)
    }

    /// The look while the pointer carries the element away; see [`Self::draggable`].
    pub fn when_dragged(self, style: impl FnOnce(Refinement) -> Refinement) -> Self {
        self.in_state(State::Dragged, style)
    }

    /// The look while a popup opened from the element is on screen.
    pub fn when_open(self, style: impl FnOnce(Refinement) -> Refinement) -> Self {
        self.in_state(State::Open, style)
    }

    /// The look while the pointer carries over the element something that it accepts.
    pub fn when_drop_target(self, style: impl FnOnce(Refinement) -> Refinement) -> Self {
        self.in_state(State::DropTarget, style)
    }

    fn in_state(mut self, state: State, style: impl FnOnce(Refinement) -> Refinement) -> Self {
        self.states.add(state, style(Refinement::default()));
        self
    }
}

/// A child can be given as plain words: `row().child("Title")`.
impl<M> From<&'static str> for Element<M> {
    fn from(words: &'static str) -> Self {
        text(words)
    }
}

impl<M> From<String> for Element<M> {
    fn from(words: String) -> Self {
        text(words)
    }
}

impl<M> Styled for Element<M> {
    fn with(mut self, prop: Prop) -> Self {
        self.props.push(prop);
        self
    }
}

impl<M> fmt::Debug for Element<M> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Element")
            .field("content", &self.content)
            .field("key", &self.key)
            .field("children", &self.children)
            .finish_non_exhaustive()
    }
}
