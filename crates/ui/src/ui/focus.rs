//! Which element receives the keyboard.

use super::Ui;
use super::field::is_typed_in_place;
use super::response::{Outcome, SurfaceEvent};
use super::scroll::Reveal;
use crate::element::{ElementId, ElementKey};
use crate::style::{State, StateSet};
use crate::tree::{Index, Node, Tree};

#[derive(Debug, Default)]
pub(super) struct Focus {
    pub current: Option<ElementId>,
    /// The keyboard was used last, so the focus should be easy to see.
    pub by_keyboard: bool,
    /// Asked by the application, for an element that may only exist in the next view.
    pub requested: Option<ElementKey>,
    /// Open dialogs, the latest on top.
    traps: Vec<Trap>,
    /// Who had the focus before a name was typed in place.
    lender: Option<ElementId>,
}

#[derive(Debug)]
struct Trap {
    id: ElementId,
    return_to: Option<ElementId>,
}

/// Where Tab goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FocusMove {
    Next,
    Previous,
}

impl<M: Clone + 'static> Ui<M> {
    /// Decides who has the focus in a new view, before it is painted: dialogs take it when they
    /// open and give it back when they close.
    pub(super) fn settle_focus(&mut self, previous: &Tree<M>, out: &mut Outcome<M>) {
        let before = self.interaction.focus.current;
        let exists = |id: &ElementId| self.tree.contains(*id);
        let was_typed_in = |id: &ElementId| previous.find(*id).is_some_and(is_typed_in_place);
        let successor = || {
            let gone = before?;
            // The neighbours of a name that was typed have nothing to do with it.
            if was_typed_in(&gone) {
                return self.interaction.focus.lender;
            }
            self.heir(gone, previous)
        };
        let mut focus = before.filter(exists).or_else(successor);

        let fallback = self.close_traps();
        focus = focus.or(fallback).filter(|id| self.tree.contains(*id));
        for index in &self.tree.reading_order {
            let node = &self.tree.nodes[*index];
            if previous.contains(node.id) || !node.flags.focus_trap {
                continue;
            }
            self.interaction.focus.traps.push(Trap {
                id: node.id,
                return_to: focus,
            });
            focus = self.first_focus(*index);
        }
        if let Some(newcomer) = self.newest_autofocus(previous) {
            if self.is_in_place(newcomer) {
                self.interaction.focus.lender = focus;
            }
            focus = Some(newcomer);
        }
        if focus.is_none() && before.is_some() {
            focus = self.trap().and_then(|trap| self.first_focus(trap));
        }
        if let Some(requested) = self.find_requested() {
            focus = Some(requested);
            self.reveals.push(Reveal::Id(requested));
            self.interaction.focus.requested = None;
        }

        if focus != before {
            let left = before.and_then(|id| previous.find(id).or_else(|| self.tree.find(id)));
            out.messages.extend(left.and_then(blur_message));
            self.interaction.focus.current = focus;
            let gained = focus.and_then(|id| self.tree.find(id));
            out.messages.extend(gained.and_then(focus_message));
            self.fields_focused(before, focus);
        }
    }

    /// Forgets the dialogs that are gone. Returns what had the focus before the topmost of them.
    fn close_traps(&mut self) -> Option<ElementId> {
        let (tree, traps) = (&self.tree, &mut self.interaction.focus.traps);
        let mut fallback = None;
        while let Some(position) = traps.iter().position(|trap| !tree.contains(trap.id)) {
            let closed = traps.remove(position);
            match traps.get_mut(position) {
                // A dialog opened from the closed one stays: it returns further back.
                Some(above) if above.return_to.is_none_or(|id| !tree.contains(id)) => {
                    above.return_to = closed.return_to;
                }
                Some(_) => {}
                None => fallback = closed.return_to,
            }
        }
        fallback
    }

    /// The element that asks for the focus inside `scope`, or the first that can have it.
    fn first_focus(&self, scope: Index) -> Option<ElementId> {
        let mut inside = Vec::new();
        self.tree.walk(scope, |_| true, &mut inside);
        let nodes = || inside.iter().map(|index| &self.tree.nodes[*index]);
        let asking = nodes().find(|node| node.flags.autofocus && node.can_focus());
        let chosen = asking.or_else(|| nodes().find(|node| can_tab(node)));
        chosen.map(|node| node.id)
    }

    fn newest_autofocus(&self, previous: &Tree<M>) -> Option<ElementId> {
        let scope = self.trap();
        let nodes =
            self.tree.nodes.iter().filter(|node| {
                node.flags.autofocus && node.can_focus() && !previous.contains(node.id)
            });
        let inside = nodes.filter(|node| self.in_scope(node.id, scope));
        inside.last().map(|node| node.id)
    }

    fn find_requested(&self) -> Option<ElementId> {
        self.find_key(self.interaction.focus.requested.as_ref()?)
    }

    /// The first element with this key that can have the focus.
    pub(super) fn find_key(&self, key: &ElementKey) -> Option<ElementId> {
        let nodes = self.tree.reading_order.iter();
        let mut nodes = nodes.map(|index| &self.tree.nodes[*index]);
        let found = nodes.find(|node| node.key.as_ref() == Some(key) && node.can_focus());
        found.map(|node| node.id)
    }

    /// Where Tab stops first inside an element, or at what is selected there, when nothing is open
    /// above it.
    pub(super) fn first_stop_in(&self, key: &ElementKey) -> Option<ElementId> {
        let scope = self.trap();
        let nodes = self.tree.reading_order.iter();
        let mut parts = nodes.filter(|index| self.tree.nodes[**index].key.as_ref() == Some(key));
        parts.find_map(|part| {
            let mut inside = Vec::new();
            self.tree.walk(*part, |_| true, &mut inside);
            let nodes = inside.iter().map(|index| &self.tree.nodes[*index]);
            let stops = nodes.filter(|node| can_tab(node) && self.in_scope(node.id, scope));
            // The first of those that are as good.
            let stop = stops.min_by_key(|node| !node.flags.selected);
            stop.map(|node| node.id)
        })
    }

    /// The topmost open dialog.
    pub(super) fn trap(&self) -> Option<Index> {
        let trap = self.interaction.focus.traps.last()?;
        self.tree.index.get(&trap.id).copied()
    }

    pub(super) fn in_scope(&self, id: ElementId, scope: Option<Index>) -> bool {
        scope.is_none_or(|scope| self.tree.is_within(id, self.tree.nodes[scope].id))
    }

    pub(super) fn set_focus(&mut self, id: Option<ElementId>, out: &mut Outcome<M>) {
        let before = std::mem::replace(&mut self.interaction.focus.current, id);
        if before == id {
            return;
        }
        out.redraw |= [before, id]
            .into_iter()
            .flatten()
            .any(|id| self.in_group(id));
        if let Some(before) = before {
            self.submit_in_place(before, out);
        }
        if let Some(node) = before.and_then(|id| self.tree.find(id)) {
            out.redraw |= shows_focus(node);
            out.messages.extend(blur_message(node));
        }
        if let Some(node) = id.and_then(|id| self.tree.find(id)) {
            out.redraw |= shows_focus(node);
            out.messages.extend(focus_message(node));
        }
        self.fields_focused(before, id);
    }

    /// Whether something around shows up along with the focus.
    fn in_group(&self, id: ElementId) -> bool {
        self.tree.path_of(id).any(|node| node.flags.hover_group)
    }

    fn fields_focused(&mut self, left: Option<ElementId>, gained: Option<ElementId>) {
        if let Some(left) = left {
            self.field_focused(left, false);
        }
        if let Some(gained) = gained {
            self.field_focused(gained, true);
        }
    }

    pub(super) fn step_focus(&mut self, step: FocusMove, out: &mut Outcome<M>) {
        self.show_focus(out);
        let scope = self.trap();
        let current = self.interaction.focus.current;
        let order = &self.tree.reading_order;
        let position = order
            .iter()
            .position(|index| Some(self.tree.nodes[*index].id) == current);
        let candidates = |positions: &mut dyn Iterator<Item = usize>| {
            positions
                .map(|position| &self.tree.nodes[order[position]])
                .find(|node| can_tab(node) && self.in_scope(node.id, scope))
                .map(|node| node.id)
        };
        // Everything after the focus, then around from the other end.
        let next = match step {
            FocusMove::Next => {
                let from = position.map_or(0, |position| position + 1);
                candidates(&mut (from..order.len()).chain(0..from))
            }
            FocusMove::Previous => {
                let from = position.unwrap_or(order.len());
                candidates(&mut (0..from).rev().chain((from..order.len()).rev()))
            }
        };
        if let Some(id) = next {
            self.set_focus(next, out);
            self.reveals.push(Reveal::Id(id));
            out.redraw |= !self.scrollers_around(id).is_empty();
            out.consumed = true;
        }
    }

    /// Pressing an element that takes text or raw input gives it the focus; pressing a button does
    /// not take the focus away from the page, nor give it to the page it floats over.
    pub(super) fn focus_pressed(&mut self, target: Index, out: &mut Outcome<M>) {
        let pressed = self.tree.nodes[target].id;
        let current = self.interaction.focus.current;
        if let Some(edited) = current.filter(|id| self.is_in_place(*id))
            && !self.tree.is_within(pressed, edited)
        {
            self.set_focus(None, out);
        }
        let takes_focus = |node: &&Node<M>| {
            let page_behind = node.surface().is_some() && node.id != pressed;
            node.flags.focusable && node.can_focus() && !page_behind
        };
        let mut path = self.tree.reach(target);
        let id = path.find(takes_focus).map(|node| node.id);
        drop(path);
        if id.is_none() {
            return;
        }
        let scope = self.trap();
        if id.is_some_and(|id| self.in_scope(id, scope)) {
            self.set_focus(id, out);
        } else if let Some(trap) = self.interaction.focus.traps.last_mut() {
            // Pressed around an open menu: it will have the focus when the menu closes.
            trap.return_to = id;
        }
    }

    pub(super) fn show_focus(&mut self, out: &mut Outcome<M>) {
        self.set_focus_visible(true, out);
    }

    pub(super) fn stop_showing_focus(&mut self, out: &mut Outcome<M>) {
        self.set_focus_visible(false, out);
    }

    fn set_focus_visible(&mut self, visible: bool, out: &mut Outcome<M>) {
        if self.interaction.focus.by_keyboard != visible {
            self.interaction.focus.by_keyboard = visible;
            let focused = self.interaction.focus.current;
            let focused = focused.and_then(|id| self.tree.find(id));
            let reacts = |node: &Node<M>| {
                node.sensitivity.contains(State::FocusVisible) || self.in_group(node.id)
            };
            out.redraw |= focused.is_some_and(reacts);
        }
    }

    /// Tells pages when they get or lose the keyboard.
    pub(super) fn sync_surface_focus(&mut self, out: &mut Outcome<M>) {
        let focused = self.surface_with_keys();
        let focused = focused.filter(|_| self.interaction.window_focused);
        if focused == self.interaction.surface_focused {
            return;
        }
        // Whoever loses the keyboard considers that every key is up.
        self.interaction.page_keys.clear();
        let consumed = out.consumed;
        if let Some(left) = self.interaction.surface_focused {
            out.pass(left, SurfaceEvent::Focused(false));
        }
        if let Some(gained) = focused {
            out.pass(gained, SurfaceEvent::Focused(true));
        }
        out.consumed = consumed;
        self.interaction.surface_focused = focused;
    }
}

/// Whether Tab stops here.
pub(super) fn can_tab<M>(node: &Node<M>) -> bool {
    can_reach(node) && !node.flags.skip_tab
}

/// Whether arrow keys stop here. A popup has the focus only while none of its items does.
pub(super) fn can_reach<M>(node: &Node<M>) -> bool {
    node.can_focus() && !(node.flags.popup && node.flags.autofocus)
}

fn shows_focus<M>(node: &Node<M>) -> bool {
    if node.field.is_some() {
        return true;
    }
    let mut focus = StateSet::default();
    focus.set(State::Focused, true);
    focus.set(State::FocusVisible, true);
    node.sensitivity.intersects(focus)
}

fn focus_message<M: Clone>(node: &Node<M>) -> Option<M> {
    node.handlers.as_ref()?.focus.clone()
}

fn blur_message<M: Clone>(node: &Node<M>) -> Option<M> {
    node.handlers.as_ref()?.blur.clone()
}
