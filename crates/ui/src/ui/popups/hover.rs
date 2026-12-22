use crate::element::{ElementId, Opening};
use crate::time::Time;
use crate::ui::Ui;
use crate::ui::response::Outcome;

/// A sub-menu to open, or to close, if the pointer stays where it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in crate::ui) struct Intent {
    /// The popup that holds the pointer.
    level: usize,
    /// Its item under the pointer, if it has a sub-menu.
    trigger: Option<ElementId>,
    pub at: Time,
}

/// Long enough to reach a sub-menu in a straight line, over the items in between.
const DELAY: f64 = 180.0;

impl<M: Clone + 'static> Ui<M> {
    /// Follows the pointer from item to item: they take the focus and open their sub-menu.
    pub(in crate::ui) fn hover_items(&mut self, out: &mut Outcome<M>) {
        if self.interaction.press.is_some() {
            return;
        }
        let find = |wanted: fn(&crate::tree::Node<M>) -> bool| {
            let hovered = self.interaction.hovered.iter();
            hovered
                .copied()
                .find(|id| self.tree.find(*id).is_some_and(wanted))
        };
        let item = find(|node| node.flags.focus_on_hover && node.can_focus());
        let focused = self.focused_id();
        if item.is_some() {
            if item != focused {
                self.set_focus(item, out);
            }
        } else if let Some(focused) = focused.and_then(|id| self.tree.find(id))
            && focused.flags.focus_on_hover
            && !self.interaction.focus.by_keyboard
        {
            // The pointer left the items: none of them is about to be chosen.
            let mut path = self.tree.path_of(focused.id);
            let menu = path
                .find(|node| node.flags.popup && node.can_focus())
                .map(|node| node.id);
            drop(path);
            self.set_focus(menu, out);
        }
        self.plan_submenu();
    }

    fn plan_submenu(&mut self) {
        let Some(over) = self.interaction.hovered.first().copied() else {
            self.popups.intent = None;
            return;
        };
        let level = self.popup_level(over);
        if level == 0 {
            self.popups.intent = None;
            return;
        }
        let has_submenu = |id: &&ElementId| {
            let node = self.tree.find(**id);
            let mut popups = node.into_iter().flat_map(|node| &node.popups);
            popups.any(|popup| popup.opening == Opening::Submenu)
        };
        let trigger = self.interaction.hovered.iter().find(has_submenu).copied();
        let current = self.popups.open.get(level).map(|popup| popup.trigger);
        if trigger == current {
            self.popups.intent = None;
            return;
        }
        let same = |intent: &Intent| intent.level == level && intent.trigger == trigger;
        if !self.popups.intent.as_ref().is_some_and(same) {
            let at = self.now + DELAY;
            self.popups.intent = Some(Intent { level, trigger, at });
        }
    }

    /// Does what the pointer has been waiting for.
    pub(in crate::ui) fn follow_intent(&mut self, out: &mut Outcome<M>) {
        let Some(intent) = self.popups.intent.filter(|intent| intent.at <= self.now) else {
            return;
        };
        self.popups.intent = None;
        self.close_from(intent.level, out);
        let trigger = intent.trigger.and_then(|id| self.tree.find(id));
        if let Some(id) = trigger
            .filter(|node| !node.flags.disabled)
            .map(|node| node.id)
        {
            self.open(id, Opening::Submenu, None, false, out);
        }
    }
}
