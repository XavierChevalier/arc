//! What a person can do.

use super::{Found, Harness, Query};
use crate::geometry::Point;
use crate::input::{Chord, Input, Key, KeyInput, PointerButton, WheelDelta};
use crate::ui::{ClipboardRequest, Response};
use accesskit::{Action, ActionData, ActionRequest, NodeId, TreeId};
use std::path::PathBuf;

impl<S, M: Clone + 'static> Harness<S, M> {
    /// Feeds an input as the shell does: messages are delivered, then the view is drawn again if
    /// needed. Returns whether the toolkit made use of it.
    pub fn input(&mut self, input: Input) -> bool {
        let response = self.ui.handle(input, self.now);
        self.absorb(response)
    }

    fn absorb(&mut self, response: Response<M>) -> bool {
        self.passthrough.extend(response.passthrough);
        self.frame.cursor = response.cursor;
        self.frame.wake = response.wake;
        let changed = self.deliver(response.messages);
        if changed || response.wake == crate::Wake::Now {
            self.refresh();
        }
        for request in response.clipboard {
            match request {
                ClipboardRequest::Write(text) => self.clipboard = text,
                ClipboardRequest::Read => {
                    self.input(Input::Paste(self.clipboard.clone()));
                }
            }
        }
        response.consumed
    }

    /// Asks for something as an assistive technology does.
    pub fn assist(&mut self, query: impl Into<Query>, action: Action, data: Option<ActionData>) {
        let target = self.find(query);
        let response = self.ui.accessibility_action(&ActionRequest {
            action,
            target_tree: TreeId::ROOT,
            target_node: NodeId(target.id.0),
            data,
        });
        self.absorb(response);
    }

    /// Composes a text with an input method, without validating it.
    pub fn compose(&mut self, text: &str) {
        let cursor = Some((text.len(), text.len()));
        self.input(Input::ImePreedit {
            text: text.to_owned(),
            cursor,
        });
    }

    /// Validates a text with an input method.
    pub fn commit(&mut self, text: &str) {
        self.input(Input::ImePreedit {
            text: String::new(),
            cursor: None,
        });
        self.input(Input::ImeCommit(text.to_owned()));
    }

    pub fn move_pointer(&mut self, x: f32, y: f32) {
        self.input(Input::PointerMoved(Point::new(x, y)));
    }

    /// Takes the pointer out of the window.
    pub fn leave(&mut self) {
        self.input(Input::PointerLeft);
    }

    pub fn press_button(&mut self, button: PointerButton) {
        self.input(Input::PointerPressed(button));
    }

    pub fn release_button(&mut self, button: PointerButton) {
        self.input(Input::PointerReleased(button));
    }

    /// Brings the pointer over the element. Fails if something else is in front.
    pub fn hover(&mut self, query: impl Into<Query>) {
        let query = query.into();
        let found = self.find(&query);
        let point = self.reachable_point(&query, &found);
        self.move_pointer(point.x, point.y);
    }

    pub fn click(&mut self, query: impl Into<Query>) {
        self.click_with(query, PointerButton::Primary);
    }

    pub fn middle_click(&mut self, query: impl Into<Query>) {
        self.click_with(query, PointerButton::Middle);
    }

    pub fn secondary_click(&mut self, query: impl Into<Query>) {
        self.click_with(query, PointerButton::Secondary);
    }

    pub fn double_click(&mut self, query: impl Into<Query>) {
        // Start from a clean slate, whatever was clicked just before.
        self.advance(1000.0);
        self.click_with(query, PointerButton::Primary);
        self.press_button(PointerButton::Primary);
        self.release_button(PointerButton::Primary);
    }

    fn click_with(&mut self, query: impl Into<Query>, button: PointerButton) {
        self.hover(query);
        self.press_button(button);
        self.release_button(button);
    }

    /// Clicks an empty spot or whatever is at this position.
    pub fn click_at(&mut self, x: f32, y: f32) {
        self.move_pointer(x, y);
        self.press_button(PointerButton::Primary);
        self.release_button(PointerButton::Primary);
    }

    /// Drags the element by this distance, in several moves, and drops it there.
    pub fn drag_by(&mut self, query: impl Into<Query>, dx: f32, dy: f32) {
        const MOVES: u8 = 4;
        self.hover(query);
        let start = self.ui.pointer().unwrap_or_default();
        self.press_button(PointerButton::Primary);
        for step in 1..=MOVES {
            let part = f32::from(step) / f32::from(MOVES);
            self.move_pointer(start.x + dx * part, start.y + dy * part);
        }
        self.release_button(PointerButton::Primary);
    }

    /// Drags the first element over the middle of the second.
    pub fn drag_to(&mut self, from: impl Into<Query>, to: impl Into<Query>) {
        let from = from.into();
        let [from_x, from_y] = self.bounds(&from).center();
        let [to_x, to_y] = self.bounds(to).center();
        self.drag_by(from, to_x - from_x, to_y - from_y);
    }

    /// Turns the wheel over the element; positive values reveal what is above.
    pub fn wheel(&mut self, query: impl Into<Query>, notches: f32) {
        self.hover(query);
        self.input(Input::Wheel(WheelDelta::Lines { x: 0.0, y: notches }));
    }

    /// Slides two fingers over the element, by logical pixels.
    pub fn swipe(&mut self, query: impl Into<Query>, dx: f32, dy: f32) {
        self.hover(query);
        self.input(Input::Wheel(WheelDelta::Pixels { x: dx, y: dy }));
    }

    /// Presses and releases a key. Returns whether the toolkit made use of it.
    pub fn press_key(&mut self, chord: impl Into<Chord>) -> bool {
        let input = KeyInput::new(chord);
        let consumed = self.input(Input::KeyDown(input.clone()));
        self.input(Input::KeyUp(input));
        consumed
    }

    /// Types on the keyboard, letter by letter.
    pub fn type_text(&mut self, text: &str) {
        for character in text.chars() {
            let key = match character {
                ' ' => Key::Space,
                '\n' => Key::Enter,
                '\t' => Key::Tab,
                other => Key::from(other),
            };
            self.press_key(key);
        }
    }

    pub fn drop_files(
        &mut self,
        query: impl Into<Query>,
        paths: impl IntoIterator<Item = PathBuf>,
    ) {
        self.hover(query);
        self.input(Input::FilesDropped(paths.into_iter().collect()));
    }

    /// Gives the focus to the element with this key, as the application may do.
    pub fn request_focus(&mut self, key: impl Into<crate::ElementKey>) {
        self.ui.request_focus(key);
        self.refresh();
    }

    /// A point of the element that the pointer can reach: its middle if possible.
    fn reachable_point(&self, query: &Query, found: &Found) -> Point {
        assert!(
            found.visible,
            "{query} is out of sight, at {:?}, in:\n{}",
            found.bounds,
            self.dump_layout()
        );
        let bounds = found.bounds;
        let steps = [0.5, 0.25, 0.75, 0.1, 0.9];
        let points = steps.iter().flat_map(|y| {
            steps
                .iter()
                .map(move |x| Point::new(bounds.x + bounds.width * x, bounds.y + bounds.height * y))
        });
        let mut points = points.into_iter();
        let reachable = points.find(|point| self.ui.reaches(found.id, *point));
        let Some(point) = reachable else {
            let [x, y] = bounds.center();
            let front = self.ui.name_at(Point::new(x, y));
            panic!(
                "{query} cannot be reached with the pointer: {front} is in front, in:\n{}",
                self.dump_layout()
            );
        };
        point
    }
}
