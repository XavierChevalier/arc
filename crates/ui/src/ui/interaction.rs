//! What the user is doing: where the pointer is, what is held, what has the focus.

use super::focus::Focus;
use super::response::Buttons;
use crate::element::ElementId;
use crate::geometry::Point;
use crate::input::{KeyInput, Modifiers, PointerButton};
use crate::style::{State, StateSet};
use crate::time::Time;

#[derive(Debug)]
pub(super) struct Interaction {
    pub pointer: Option<Point>,
    pub modifiers: Modifiers,
    pub buttons: Buttons,
    /// The element under the pointer and its ancestors, from the inside out.
    pub hovered: Vec<ElementId>,
    /// The elements that the user has come to; see `on_linger`.
    pub lingering: Vec<ElementId>,
    pub press: Option<Press>,
    pub clicks: ClickCounter,
    /// The surface that receives the pointer until every button is released.
    pub captured: Option<ElementId>,
    /// Keys that went down in a page: only those are released there.
    pub page_keys: Vec<KeyInput>,
    /// The page that believes the pointer is over it.
    pub surface_hovered: Option<u64>,
    /// The page that believes it has the focus.
    pub surface_focused: Option<u64>,
    pub focus: Focus,
    /// The element that the pointer carries, and the one that would receive it.
    pub dragged: Option<ElementId>,
    pub drop_target: Option<ElementId>,
    /// What the keyboard has brought the focus to, and everything around it.
    pub keyboard_path: Vec<ElementId>,
    pub window_focused: bool,
}

impl Default for Interaction {
    fn default() -> Self {
        Self {
            pointer: None,
            modifiers: Modifiers::NONE,
            buttons: Buttons::default(),
            hovered: Vec::new(),
            lingering: Vec::new(),
            press: None,
            clicks: ClickCounter::default(),
            captured: None,
            page_keys: Vec::new(),
            surface_hovered: None,
            surface_focused: None,
            focus: Focus::default(),
            dragged: None,
            drop_target: None,
            keyboard_path: Vec::new(),
            window_focused: true,
        }
    }
}

/// A button went down on an element that cares.
#[derive(Clone, Copy, Debug)]
pub(super) struct Press {
    pub id: ElementId,
    pub button: PointerButton,
    pub origin: Point,
    /// Where the pointer was at the last drag message.
    pub last: Point,
    pub dragging: bool,
    pub clicks: u8,
}

impl Interaction {
    pub(super) fn state_of(&self, id: ElementId) -> StateSet {
        let mut state = StateSet::default();
        let hovered = self.hovered.contains(&id);
        state.set(State::Hovered, hovered);
        let pressed = self.press.is_some_and(|press| {
            press.id == id && press.button == PointerButton::Primary && (hovered || press.dragging)
        });
        state.set(State::Pressed, pressed);
        let focused = self.focus.current == Some(id);
        state.set(State::Focused, focused);
        state.set(State::FocusVisible, focused && self.focus.by_keyboard);
        state.set(State::Dragged, self.dragged == Some(id));
        state.set(State::DropTarget, self.drop_target == Some(id));
        state
    }
}

/// Tells double clicks from two clicks.
#[derive(Debug, Default)]
pub(super) struct ClickCounter {
    last: Option<LastClick>,
}

#[derive(Debug)]
struct LastClick {
    time: Time,
    position: Point,
    button: PointerButton,
    target: Option<ElementId>,
    count: u8,
}

impl ClickCounter {
    const DELAY: f64 = 450.0;
    const DISTANCE: f32 = 5.0;

    /// The count of the latest press.
    pub(super) fn current(&self) -> u8 {
        self.last.as_ref().map_or(1, |last| last.count)
    }

    /// How many times in a row the button went down here, this time included.
    pub(super) fn press(
        &mut self,
        button: PointerButton,
        target: Option<ElementId>,
        position: Point,
        time: Time,
    ) -> u8 {
        let follows = self.last.as_ref().filter(|last| {
            last.button == button
                && last.target == target
                && time.since(last.time) <= Self::DELAY
                && last.position.distance(position) <= Self::DISTANCE
        });
        let count = follows.map_or(1, |last| last.count.saturating_add(1));
        self.last = Some(LastClick {
            time,
            position,
            button,
            target,
            count,
        });
        count
    }
}
