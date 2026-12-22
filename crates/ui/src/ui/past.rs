//! What a new view does not say because it depends on the previous frame.

use super::dresser::Appearance;
use super::popups::{OpenPopup, hang_popups};
use super::scroll::rows_to_build;
use crate::element::{Element, ElementId};
use crate::memory::Memory;
use crate::time::Time;
use crate::tree::{self, Departed, Tree, pin};

pub(super) struct Past<'a, M> {
    pub previous: &'a mut Tree<M>,
    pub memory: &'a Memory,
    pub open: &'a [OpenPopup],
    /// Shown in the element below what the pointer carries.
    pub hint: Option<(ElementId, Element<M>)>,
    /// Height of the window.
    pub window: f32,
    pub now: Time,
}

impl<M> tree::Past<M> for Past<'_, M> {
    fn expand(&mut self, id: ElementId, element: &mut Element<M>) {
        if let Some(list) = &mut element.list {
            element.children = rows_to_build(id, list, self.memory, self.window, self.now);
        }
        hang_popups(id, element, self.open);
        if let Some((_, hint)) = self.hint.take_if(|(target, _)| *target == id) {
            element.children.push(hint);
        }
    }

    fn departed(&mut self, parent: ElementId, present: &[ElementId]) -> Vec<Departed<M>> {
        let Some(parent) = self.previous.index.get(&parent) else {
            return Vec::new();
        };
        let parent = &self.previous.nodes[*parent];
        if parent.list.is_some() {
            // Scrolled out of sight, most likely.
            return Vec::new();
        }
        let family = parent.children.clone();
        let mut departed = Vec::new();
        let mut after = None;
        for index in family {
            let id = self.previous.nodes[index].id;
            if present.contains(&id) {
                after = Some(id);
            } else if self.lingers(index) {
                let element = self.let_go(index);
                departed.push(Departed { id, after, element });
                after = Some(id);
            }
        }
        departed
    }
}

impl<M> Past<'_, M> {
    fn lingers(&self, index: usize) -> bool {
        let node = &self.previous.nodes[index];
        if node.flags.leaving {
            let appearance = self.memory.get::<Appearance>(node.id);
            return appearance.is_some_and(|appearance| !appearance.is_over(self.now));
        }
        node.motion
            .as_ref()
            .is_some_and(|motion| motion.exit.is_some())
    }

    fn let_go(&mut self, index: usize) -> Element<M> {
        let node = &self.previous.nodes[index];
        let exit = node.motion.as_ref().and_then(|motion| motion.exit);
        let folds = exit.is_some_and(|(to, _)| to.height < 1.0);
        let already_gone = node.flags.leaving;
        let place = self.previous.laid_out(index);
        let mut element = self.previous.dismantle(index);
        if !already_gone && !folds {
            pin(&mut element, place);
        }
        element
    }
}
