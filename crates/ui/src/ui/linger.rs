//! Elements that stay as long as the user has something to do with them.

use super::Ui;
use super::hover::hit;
use super::response::Outcome;
use crate::element::{ElementId, Linger};
use crate::tree::Node;

impl<M: Clone + 'static> Ui<M> {
    pub(super) fn sync_lingering(&mut self, out: &mut Outcome<M>) {
        let now = self.occupied();
        let before = &self.interaction.lingering;
        let message = |id: &ElementId, choose: fn(&Linger<M>) -> &M| {
            let linger = self.tree.find(*id).and_then(linger);
            linger.map(|linger| choose(linger).clone())
        };
        let gone = before.iter().filter(|id| !now.contains(id));
        let gone: Vec<M> = gone.filter_map(|id| message(id, |l| &l.go)).collect();
        let come = now.iter().filter(|id| !before.contains(id));
        let come: Vec<M> = come.filter_map(|id| message(id, |l| &l.come)).collect();
        out.messages.extend(gone);
        out.messages.extend(come);
        self.interaction.lingering = now;
    }

    /// The elements around what the user is doing that want to know about it.
    fn occupied(&self) -> Vec<ElementId> {
        let below = self
            .interaction
            .pointer
            .and_then(|pointer| hit(&self.tree, pointer))
            .map(|index| self.tree.nodes[index].id);
        // What is carried has left its place.
        let press = self.interaction.press.filter(|_| self.carrying.is_none());
        let held = press.map(|press| press.id);
        let open = self.popups.open.iter().map(|popup| popup.trigger);
        let focus = &self.interaction.focus;
        let keyboard = focus.current.filter(|_| focus.by_keyboard);
        let mut occupied = Vec::new();
        for id in below.into_iter().chain(held).chain(open).chain(keyboard) {
            // Through the menus, up to what they hang from.
            for node in self.tree.path_of(id) {
                if linger(node).is_some() && !occupied.contains(&node.id) {
                    occupied.push(node.id);
                }
            }
        }
        occupied
    }
}

fn linger<M>(node: &Node<M>) -> Option<&Linger<M>> {
    let handlers = node.handlers.as_ref()?;
    handlers.linger.as_ref().filter(|_| !node.flags.disabled)
}
