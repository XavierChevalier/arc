//! Finds what is under the pointer and tells who is concerned.

use super::Ui;
use super::response::{Outcome, SurfaceEvent};
use crate::element::{ElementId, Handlers};
use crate::geometry::{Point, rounded_contains};
use crate::input::Cursor;
use crate::style::State;
use crate::tree::{Index, Node, Tree};

/// The topmost element that stops the pointer at `point`.
pub(super) fn hit<M>(tree: &Tree<M>, point: Point) -> Option<Index> {
    let candidates = tree.paint_order.iter().rev().copied();
    candidates
        .into_iter()
        .find(|index| tree.nodes[*index].stops_pointer() && is_over(tree, *index, point))
}

fn is_over<M>(tree: &Tree<M>, index: Index, point: Point) -> bool {
    let node = &tree.nodes[index];
    node.place.clip.contains(point.x, point.y)
        && holds(node, point)
        && within_rounded_clips(tree, node, point)
}

fn holds<M>(node: &Node<M>, point: Point) -> bool {
    let local = node.place.transform.invert(point);
    local.is_some_and(|local| rounded_contains(node.place.rect, node.style.look.corners.0, local))
}

/// `Place::clip` is a plain rectangle: the rounded corners of the ancestors are checked here.
fn within_rounded_clips<M>(tree: &Tree<M>, node: &Node<M>, point: Point) -> bool {
    let mut node = node;
    while let Some(parent) = node.parent.filter(|_| !node.floats()) {
        node = &tree.nodes[parent];
        if node.clips() && !holds(node, point) {
            return false;
        }
    }
    true
}

impl<M: Clone + 'static> Ui<M> {
    pub(super) fn target(&self) -> Option<Index> {
        hit(&self.tree, self.interaction.pointer?)
    }

    /// The closest element from `index` outwards that wants the interaction, unless disabled: a
    /// disabled button does not let its row react in its place.
    pub(super) fn responder(
        &self,
        index: Index,
        wants: impl Fn(&Handlers<M>) -> bool,
    ) -> Option<&Node<M>> {
        let mut path = self.tree.reach(index);
        let node = path.find(|node| node.handlers.as_ref().is_some_and(|h| wants(h)))?;
        (!node.flags.disabled).then_some(node)
    }

    /// Brings hover up to date with the pointer and the tree.
    pub(super) fn update_hover(&mut self, out: &mut Outcome<M>) {
        let path = self.hover_path();
        if path == self.interaction.hovered {
            return;
        }
        let before = std::mem::replace(&mut self.interaction.hovered, path);
        let after = self.interaction.hovered.clone();
        let pressed = self.interaction.press.map(|press| press.id);
        // Its time stops, or starts again, at the next frame.
        let expires = |node: &Node<M>| {
            let handlers = node.handlers.as_ref();
            handlers.is_some_and(|handlers| handlers.expiry.is_some())
        };
        let reacts = |node: &Node<M>| {
            node.flags.hover_group
                || expires(node)
                || node.sensitivity.contains(State::Hovered)
                || (pressed == Some(node.id) && node.sensitivity.contains(State::Pressed))
        };
        for id in before.iter().filter(|id| !after.contains(id)) {
            if let Some(node) = self.tree.find(*id) {
                out.redraw |= reacts(node);
                send_hover(node, false, out);
            }
        }
        for id in after.iter().rev().filter(|id| !before.contains(id)) {
            if let Some(node) = self.tree.find(*id) {
                out.redraw |= reacts(node);
                send_hover(node, true, out);
            }
        }
    }

    /// The pointer moved: only then does the element below know it is meant.
    pub(super) fn tell_pointed(&self, out: &mut Outcome<M>) {
        let target = self.target();
        let pointed = target.and_then(|index| self.responder(index, |h| h.point.is_some()));
        let message = pointed.and_then(|node| node.handlers.as_ref()?.point.clone());
        out.messages
            .extend(message.filter(|_| self.interaction.press.is_none()));
    }

    fn hover_path(&self) -> Vec<ElementId> {
        let interaction = &self.interaction;
        if self.carrying.is_some() {
            return Vec::new();
        }
        if let Some(captured) = interaction.captured {
            return self.tree.path_of(captured).map(|node| node.id).collect();
        }
        let Some(target) = self.target() else {
            return Vec::new();
        };
        let path = self.tree.reach(target).map(|node| node.id);
        match interaction.press {
            // While a button holds an element, nothing else reacts.
            Some(press) => path.skip_while(|id| *id != press.id).collect(),
            None => path.collect(),
        }
    }

    /// Tells the elements of the previous frame that vanished under the pointer.
    pub(super) fn leave_vanished(&mut self, previous: &Tree<M>, out: &mut Outcome<M>) {
        let tree = &self.tree;
        self.interaction.hovered.retain(|id| {
            let exists = tree.contains(*id);
            if !exists && let Some(node) = previous.find(*id) {
                send_hover(node, false, out);
            }
            exists
        });
    }

    /// Tells pages when the pointer goes away from them.
    pub(super) fn sync_surface_hover(&mut self, out: &mut Outcome<M>) {
        let over = self.interaction.hovered.first();
        let over = over.and_then(|id| self.tree.find(*id)?.surface());
        if over != self.interaction.surface_hovered {
            if let Some(left) = self.interaction.surface_hovered {
                let consumed = out.consumed;
                out.pass(left, SurfaceEvent::PointerLeft);
                out.consumed = consumed;
            }
            self.interaction.surface_hovered = over;
        }
    }

    pub(super) fn cursor(&self) -> Cursor {
        if self.carrying.is_some() {
            return Cursor::Grabbing;
        }
        let holder = self.interaction.press.map(|press| press.id);
        let from = holder.or_else(|| self.interaction.hovered.first().copied());
        let cursor = from.and_then(|id| {
            let mut path = self.tree.path_of(id);
            path.find_map(|node| node.style.look.cursor)
        });
        cursor.unwrap_or_default()
    }
}

fn send_hover<M: Clone>(node: &Node<M>, entered: bool, out: &mut Outcome<M>) {
    let Some(handlers) = node.handlers.as_ref().filter(|_| !node.flags.disabled) else {
        return;
    };
    let message = if entered {
        &handlers.enter
    } else {
        &handlers.leave
    };
    out.messages.extend(message.clone());
}
