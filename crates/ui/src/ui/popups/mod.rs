//! Open menus and popovers.

mod hover;
mod open;

pub(super) use hover::Intent;
pub(super) use open::{OpenPopup, hang_popups};

use super::Ui;
use super::response::Outcome;
use crate::element::{ElementId, ElementKey, Opening};
use crate::geometry::Point;
use crate::input::{Key, KeyInput, Modifiers, PointerButton};
use crate::scene::Rect;
use crate::time::{Time, Wake};
use crate::tree::{Index, Node};
use accesskit::Role;

#[derive(Debug, Default)]
pub(super) struct Popups {
    /// Each one opened from inside the one before.
    pub open: Vec<OpenPopup>,
    /// What the pointer is about to open or to close.
    intent: Option<Intent>,
    /// Where the button that opened the last popup went down, while it is held.
    held: Option<Point>,
    /// The letters typed to find an item, and when.
    typed: Option<(String, Time)>,
}

impl<M: Clone + 'static> Ui<M> {
    /// Opens the popup of the element with this key, as if the user had asked with the keyboard.
    pub fn open_popup(&mut self, key: impl Into<ElementKey>) {
        let key = key.into();
        let mut nodes = self.tree.nodes.iter();
        let found = nodes.find(|node| node.key.as_ref() == Some(&key) && !node.popups.is_empty());
        if let Some((id, opening)) = found.map(|node| (node.id, node.popups[0].opening)) {
            self.open(id, opening, None, true, &mut Outcome::default());
        }
    }

    /// Closes every open popup.
    pub fn close_popups(&mut self) {
        self.close_from(0, &mut Outcome::default());
    }

    fn open(
        &mut self,
        trigger: ElementId,
        opening: Opening,
        at: Option<Rect>,
        by_keyboard: bool,
        out: &mut Outcome<M>,
    ) {
        self.close_from(self.popup_level(trigger), out);
        self.popups.open.push(OpenPopup {
            trigger,
            opening,
            at,
            by_keyboard,
        });
        out.redraw = true;
        out.consumed = true;
    }

    pub(super) fn close_from(&mut self, level: usize, out: &mut Outcome<M>) {
        if level < self.popups.open.len() {
            self.popups.open.truncate(level);
            self.popups.intent = None;
            self.popups.typed = None;
            out.redraw = true;
        }
    }

    pub(super) fn close_all(&mut self, out: &mut Outcome<M>) {
        self.close_from(0, out);
    }

    /// How many open popups contain the element.
    fn popup_level(&self, id: ElementId) -> usize {
        self.tree
            .path_of(id)
            .filter(|node| node.flags.popup)
            .count()
    }

    /// The content of an open popup.
    fn popup_content(&self, level: usize) -> Option<&Node<M>> {
        let trigger = self.tree.find(self.popups.open.get(level)?.trigger)?;
        let mut children = self.tree.nodes[trigger.children.clone()].iter();
        children.find(|node| node.flags.popup && !node.flags.leaving)
    }

    /// Forgets the popups whose element is gone.
    pub(super) fn forget_popups(&mut self) {
        let alive = |popup: &OpenPopup| {
            let node = self.tree.find(popup.trigger);
            node.is_some_and(|node| {
                let known = node
                    .popups
                    .iter()
                    .any(|known| known.opening == popup.opening);
                known && !node.flags.leaving && !node.flags.disabled
            })
        };
        let alive = self
            .popups
            .open
            .iter()
            .take_while(|popup| alive(popup))
            .count();
        self.popups.open.truncate(alive);
    }

    /// Opens and closes popups when a button goes down. Returns whether the press is used up.
    pub(super) fn press_popups(
        &mut self,
        target: Option<Index>,
        button: PointerButton,
        position: Point,
        out: &mut Outcome<M>,
    ) -> bool {
        let level = target.map_or(0, |target| self.popup_level(self.tree.nodes[target].id));
        let swallows = level == 0 && self.is_menu(0) && button != PointerButton::Secondary;
        let opened = target.and_then(|target| self.asks_for_popup(target, button));
        let already = opened.and_then(|(id, opening)| self.open_level(id, opening));
        match (opened, already) {
            (Some((_, Opening::Submenu)), Some(_)) => true,
            // The button of a menu closes it too.
            (Some((_, Opening::Press)), Some(already)) => {
                self.close_from(already, out);
                true
            }
            (Some((id, opening)), _) => {
                let spot = Rect::new(position.x, position.y, 0.0, 0.0);
                let at = (opening == Opening::Context).then_some(spot);
                self.open(id, opening, at, false, out);
                self.popups.held = Some(position);
                true
            }
            (None, _) => {
                self.close_from(level, out);
                out.consumed |= swallows;
                swallows
            }
        }
    }

    /// The element under the pointer that has a popup for this button, unless something closer
    /// wants the button for itself.
    fn asks_for_popup(&self, target: Index, button: PointerButton) -> Option<(ElementId, Opening)> {
        let context = button == PointerButton::Secondary;
        if !context && button != PointerButton::Primary {
            return None;
        }
        for node in self.tree.reach(target) {
            let popup = node
                .popups
                .iter()
                .find(|popup| (popup.opening == Opening::Context) == context);
            if let Some(popup) = popup {
                return (!node.flags.disabled).then_some((node.id, popup.opening));
            }
            let wants = node.handlers.as_ref().is_some_and(|handlers| {
                if context {
                    handlers.secondary_click.is_some()
                } else {
                    handlers.takes_primary()
                }
            });
            if wants || node.field.is_some() && !context {
                return None;
            }
        }
        None
    }

    fn open_level(&self, trigger: ElementId, opening: Opening) -> Option<usize> {
        let mut open = self.popups.open.iter();
        open.position(|popup| popup.trigger == trigger && popup.opening == opening)
    }

    /// Whether a popup is a menu: a press elsewhere only closes it, without reaching what is there.
    fn is_menu(&self, level: usize) -> bool {
        let content = self.popup_content(level);
        let role = content.and_then(|node| node.semantics.as_ref()?.role);
        matches!(role, Some(Role::Menu | Role::ListBox))
    }

    /// The button that opened a menu is released over one of its items: that is a choice.
    pub(super) fn release_popups(&mut self, out: &mut Outcome<M>) {
        let (from, to) = (self.popups.held.take(), self.interaction.pointer);
        let distance = from.zip(to).map(|(from, to)| from.distance(to));
        // A menu may open right under the pointer: only a movement makes a choice.
        if distance.is_none_or(|distance| distance < 6.0) || self.interaction.press.is_some() {
            return;
        }
        let chosen = self.target().and_then(|target| {
            let mut path = self.tree.reach(target);
            path.find(|node| node.flags.dismisses).map(|node| node.id)
        });
        if let Some(chosen) = chosen {
            self.activate(chosen, out);
        }
    }

    /// Closes the popups around an element that has just been activated.
    pub(super) fn dismiss_after(&mut self, activated: ElementId, out: &mut Outcome<M>) {
        if self
            .tree
            .find(activated)
            .is_some_and(|node| node.flags.dismisses)
        {
            self.close_all(out);
        }
    }

    /// Opens the popup that Enter or a click on the element would. Returns whether there is one.
    pub(super) fn activate_popup(&mut self, id: ElementId, out: &mut Outcome<M>) -> bool {
        let node = self.tree.find(id).filter(|node| !node.flags.disabled);
        let popup = node.and_then(|node| {
            node.popups
                .iter()
                .find(|popup| popup.opening != Opening::Context)
        });
        let Some(opening) = popup.map(|popup| popup.opening) else {
            return false;
        };
        match self.open_level(id, opening) {
            Some(level) => self.close_from(level, out),
            None => self.open(id, opening, None, true, out),
        }
        true
    }

    /// Opens the closest context menu around an element, below it.
    pub(super) fn open_context_menu(&mut self, id: ElementId, out: &mut Outcome<M>) -> bool {
        let mut path = self.tree.path_of(id);
        let owner = path.find(|node| {
            let mut popups = node.popups.iter();
            !node.flags.disabled && popups.any(|popup| popup.opening == Opening::Context)
        });
        let owner = owner.map(|node| node.id);
        drop(path);
        if let Some(owner) = owner {
            self.open(owner, Opening::Context, None, true, out);
        }
        owner.is_some()
    }

    /// Keys with a meaning because of popups. Returns whether one was used.
    pub(super) fn popup_key(&mut self, input: &KeyInput, out: &mut Outcome<M>) -> bool {
        let focused = self.focused_id();
        let plain = input.modifiers == Modifiers::NONE;
        let by_function = input.key == Key::Function(10) && input.modifiers == Modifiers::SHIFT;
        if by_function || (input.key == Key::ContextMenu && plain) {
            return focused.is_some_and(|id| self.open_context_menu(id, out));
        }
        if !plain {
            return false;
        }
        let depth = self.popups.open.len();
        let nested = self.popups.open.last().map(|popup| popup.opening);
        match input.key {
            Key::Escape if depth > 0 => self.close_from(depth - 1, out),
            Key::ArrowLeft if nested == Some(Opening::Submenu) => self.close_from(depth - 1, out),
            Key::ArrowRight | Key::ArrowDown => {
                let wanted = if input.key == Key::ArrowDown {
                    Opening::Press
                } else {
                    Opening::Submenu
                };
                let opens = focused.filter(|id| {
                    let node = self.tree.find(*id);
                    let mut popups = node.into_iter().flat_map(|node| &node.popups);
                    popups.any(|popup| popup.opening == wanted)
                });
                let Some(id) = opens.filter(|id| self.open_level(*id, wanted).is_none()) else {
                    return false;
                };
                self.open(id, wanted, None, true, out);
            }
            _ => return self.find_by_letter(input, out),
        }
        out.consumed = true;
        true
    }

    /// Goes to the item of the menu that starts with the letters typed.
    fn find_by_letter(&mut self, input: &KeyInput, out: &mut Outcome<M>) -> bool {
        const PAUSE: f64 = 800.0;
        let Some(level) = self
            .popups
            .open
            .len()
            .checked_sub(1)
            .filter(|level| self.is_menu(*level))
        else {
            return false;
        };
        let (Key::Character(_), Some(text)) = (&input.key, &input.text) else {
            return false;
        };
        let typed = self.popups.typed.take();
        let typed = typed.filter(|(_, at)| self.now.since(*at) < PAUSE);
        let typed = typed.map(|(typed, _)| typed).unwrap_or_default() + &text.to_lowercase();
        let Some(scope) = self.popup_content(level).map(|node| node.id) else {
            return false;
        };
        let items = self.focusable_inside(scope);
        let current = items.iter().position(|id| Some(*id) == self.focused_id());
        // The same letter again goes to the next item; a longer word may stay here.
        let from = current.map_or(0, |position| {
            position + usize::from(typed.chars().count() == 1)
        });
        let names = |id: &ElementId| {
            let index = self.tree.index.get(id).copied()?;
            crate::semantics::accessible_name(&self.tree, index)
        };
        let starts =
            |id: &&ElementId| names(id).is_some_and(|name| name.to_lowercase().starts_with(&typed));
        let count = items.len();
        let mut order = items.iter().cycle().skip(from).take(count);
        let found = order.find(starts).copied();
        self.popups.typed = Some((typed, self.now));
        if found.is_some() {
            self.show_focus(out);
            self.go_to(found, out);
        }
        out.consumed = true;
        true
    }

    /// When the popups will need a frame.
    pub(super) fn popup_wake(&self) -> Wake {
        self.popups
            .intent
            .map_or(Wake::Idle, |intent| Wake::At(intent.at))
    }
}
