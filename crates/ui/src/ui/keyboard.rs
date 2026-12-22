//! Keys go to the focused element, then to its ancestors.

use super::Ui;
use super::focus::FocusMove;
use super::press::react;
use super::response::{Outcome, SurfaceEvent};
use crate::element::ElementId;
use crate::geometry::Point;
use crate::input::{Key, KeyInput, Modifiers};
use crate::tree::{Index, Node};

impl<M: Clone + 'static> Ui<M> {
    pub(super) fn key_down(&mut self, input: KeyInput, out: &mut Outcome<M>) {
        self.interaction.modifiers = input.modifiers;
        if input.key == Key::Escape && self.cancel_press(None, out) {
            out.consumed = true;
            return;
        }
        if let Some(surface) = self.surface_with_keys() {
            self.interaction.page_keys.push(input.clone());
            out.pass(surface, SurfaceEvent::KeyDown(input));
            return;
        }
        let in_field = self.focused_field().is_some();
        if input.key == Key::Tab || (is_arrow(&input.key) && !in_field) {
            self.show_focus(out);
        }
        if in_field {
            let own = self.focused().and_then(|node| known_key(node, &input));
            if own.is_some() {
                out.send(own);
                return;
            }
            if self.field_key(&input, out) {
                out.consumed = true;
                return;
            }
        }
        if self.popup_key(&input, out) {
            self.show_focus(out);
            return;
        }
        let message = self.key_message(&input);
        if message.is_some() {
            out.send(message);
            return;
        }
        if self.slider_key(&input, out) || self.arrow_key(&input, out) {
            return;
        }
        match &input.key {
            Key::Tab if input.modifiers == Modifiers::SHIFT => {
                self.step_focus(FocusMove::Previous, out);
            }
            Key::Tab if input.modifiers == Modifiers::NONE => {
                self.step_focus(FocusMove::Next, out);
            }
            Key::Enter | Key::Space if !input.repeat => {
                if let Some(focused) = self.interaction.focus.current {
                    self.activate(focused, out);
                }
            }
            Key::Escape => out.send(self.escape_message()),
            _ => {}
        }
        if !out.consumed {
            self.scroll_with_keys(&input, out);
        }
    }

    pub(super) fn key_up(&mut self, input: KeyInput, out: &mut Outcome<M>) {
        self.interaction.modifiers = input.modifiers;
        let held = &mut self.interaction.page_keys;
        let known = held.iter().any(|down| down.is_same_key(&input));
        held.retain(|down| !down.is_same_key(&input));
        // The Enter that opened a page from an address must not also be released in that page.
        if let Some(surface) = self.surface_with_keys().filter(|_| known) {
            out.pass(surface, SurfaceEvent::KeyUp(input));
        }
    }

    pub(super) fn ime(&self, event: SurfaceEvent, out: &mut Outcome<M>) {
        if let Some(surface) = self.surface_with_keys() {
            out.pass(surface, event);
        }
    }

    fn focused(&self) -> Option<&Node<M>> {
        self.tree.find(self.interaction.focus.current?)
    }

    /// The page that has the keyboard for itself.
    pub(super) fn surface_with_keys(&self) -> Option<u64> {
        let node = self.focused().filter(|node| !node.flags.disabled)?;
        node.surface()
    }

    /// Where keys start from: the focus, or else the open dialog, or else the whole view.
    pub(super) fn key_origin(&self) -> Index {
        let focused = self.interaction.focus.current;
        let focused = focused.and_then(|id| self.tree.index.get(&id).copied());
        // The view is the first child of the invisible root.
        focused.or_else(|| self.trap()).unwrap_or(1)
    }

    fn key_message(&self, input: &KeyInput) -> Option<M> {
        let mut popup = false;
        // A menu is no part of the row it was opened from, whose keys must not work in it. Those
        // of the view work everywhere.
        let mut path = self.tree.path(self.key_origin());
        path.find_map(|node| {
            let concerned = !popup || node.parent == Some(0);
            popup |= node.flags.popup;
            known_key(node, input).filter(|_| concerned)
        })
    }

    fn escape_message(&self) -> Option<M> {
        let escape = |node: &Node<M>| {
            let handlers = node.handlers.as_ref().filter(|_| !node.flags.disabled)?;
            handlers.escape.clone()
        };
        let mut path = self.tree.path(self.key_origin());
        path.find_map(escape).or_else(|| {
            let from_top = self.tree.paint_order.iter().rev();
            let mut nodes = from_top.map(|index| &self.tree.nodes[*index]);
            nodes.find_map(escape)
        })
    }

    /// Does what a click would.
    pub(super) fn activate(&mut self, id: ElementId, out: &mut Outcome<M>) {
        let Some(node) = self.tree.find(id).filter(|node| !node.flags.disabled) else {
            return;
        };
        let click = self.click_at(node, middle(node));
        out.send(react(node, |handlers| handlers.click.as_ref(), click));
        out.send(self.sent_by(id));
        self.activate_popup(id, out);
        self.dismiss_after(id, out);
    }
}

pub(super) fn middle<M>(node: &Node<M>) -> Point {
    let [x, y] = node.place.window_rect().center();
    Point::new(x, y)
}

fn known_key<M: Clone>(node: &Node<M>, input: &KeyInput) -> Option<M> {
    let handlers = node.handlers.as_ref().filter(|_| !node.flags.disabled)?;
    let known = handlers.keys.iter().find(|(chord, _)| input.matches(chord));
    known.map(|(_, message)| message.clone())
}

fn is_arrow(key: &Key) -> bool {
    matches!(
        key,
        Key::ArrowUp | Key::ArrowDown | Key::ArrowLeft | Key::ArrowRight
    )
}
