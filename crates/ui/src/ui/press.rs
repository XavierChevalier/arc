//! Buttons going down and up, clicks and drags.

use super::Ui;
use super::hover::hit;
use super::interaction::Press;
use super::response::{Outcome, SurfaceEvent};
use crate::element::{Click, Drag, DragPhase, ElementId, FileDrop, Handlers};
use crate::geometry::Point;
use crate::input::PointerButton;
use crate::style::{Anchor, AnchorTarget, State};
use crate::time::Time;
use crate::tree::{Index, Node, Tree};
use std::path::PathBuf;

/// How far the pointer moves before a press becomes a drag.
const DRAG_THRESHOLD: f32 = 4.0;

impl<M: Clone + 'static> Ui<M> {
    pub(super) fn pointer_moved(&mut self, position: Point, out: &mut Outcome<M>) {
        self.interaction.pointer = Some(position);
        if self.move_scrollbars(out) {
            return;
        }
        self.continue_drag(position, out);
        self.update_hover(out);
        self.tell_pointed(out);
        self.hover_items(out);
        self.to_surface(out, |position, interaction| SurfaceEvent::PointerMoved {
            position,
            modifiers: interaction.modifiers,
            buttons: interaction.buttons,
        });
    }

    pub(super) fn pointer_left(&mut self, out: &mut Outcome<M>) {
        // While a button is held, the pointer may go around outside the window.
        let interaction = &self.interaction;
        let held = interaction.press.is_some() || interaction.captured.is_some();
        if !held && self.bar_drag.is_none() {
            self.interaction.pointer = None;
            self.move_scrollbars(out);
            self.update_hover(out);
        }
    }

    pub(super) fn pointer_pressed(
        &mut self,
        button: PointerButton,
        now: Time,
        out: &mut Outcome<M>,
    ) {
        self.interaction.buttons.set(button, true);
        self.dismiss_tooltip(out);
        let Some(position) = self.interaction.pointer else {
            return;
        };
        self.update_hover(out);
        if button == PointerButton::Primary && self.press_scrollbar(position, out) {
            return;
        }
        let target = self.target();
        let target_id = target.map(|index| self.tree.nodes[index].id);
        let clicks = &mut self.interaction.clicks;
        let clicks = clicks.press(button, target_id, position, now);

        self.stop_showing_focus(out);
        self.press_outside(target, out);
        if self.press_popups(target, button, position, out) {
            return;
        }
        let Some(target) = target else {
            return;
        };
        self.focus_pressed(target, out);
        if self.interaction.captured.is_some() || self.tree.nodes[target].surface().is_some() {
            let captured = self.interaction.captured.or(target_id);
            self.interaction.captured = captured.filter(|_| self.interaction.buttons.any());
            self.to_surface(out, |position, interaction| SurfaceEvent::PointerPressed {
                position,
                button,
                clicks,
                modifiers: interaction.modifiers,
            });
        } else if self.interaction.press.is_none() {
            self.begin_press(target, button, position, clicks, out);
        }
    }

    fn begin_press(
        &mut self,
        target: Index,
        button: PointerButton,
        position: Point,
        clicks: u8,
        out: &mut Outcome<M>,
    ) {
        out.consumed |= !matches!(button, PointerButton::Back | PointerButton::Forward);
        let wants: fn(&Handlers<M>) -> bool = match button {
            PointerButton::Primary => Handlers::takes_primary,
            PointerButton::Middle => |handlers| handlers.middle_click.is_some(),
            PointerButton::Secondary => |handlers| handlers.secondary_click.is_some(),
            PointerButton::Back | PointerButton::Forward => return,
        };
        let field = self.tree.reach(target).find(|node| node.field.is_some());
        let field = field
            .filter(|_| button == PointerButton::Primary)
            .map(|node| node.id);
        let Some(node) = field.map_or_else(
            || self.responder(target, wants),
            |id| self.tree.find(id).filter(|node| !node.flags.disabled),
        ) else {
            return;
        };
        let click = self.click_at(node, position);
        if button == PointerButton::Secondary {
            out.messages
                .extend(react(node, |h| h.secondary_click.as_ref(), click));
            return;
        }
        if button == PointerButton::Primary {
            out.messages
                .extend(react(node, |h| h.press.as_ref(), click));
            out.redraw |= node.sensitivity.contains(State::Pressed);
        }
        self.interaction.press = Some(Press {
            id: node.id,
            button,
            origin: position,
            last: position,
            dragging: false,
            clicks,
        });
        if let Some(id) = field {
            self.press_field(id, position, clicks, out);
        } else if button == PointerButton::Primary
            && let Some(press) = self.interaction.press
        {
            self.slide_to(press.id, position, out);
        }
        self.update_hover(out);
    }

    /// Menus close when the pointer goes down elsewhere, whatever is there.
    fn press_outside(&self, target: Option<Index>, out: &mut Outcome<M>) {
        for node in &self.tree.nodes {
            let message = node
                .handlers
                .as_ref()
                .and_then(|h| h.press_outside.as_ref());
            let Some(message) = message else {
                continue;
            };
            let hangs = matches!(
                node.style.look.anchor,
                Some(Anchor {
                    target: AnchorTarget::Parent,
                    ..
                })
            );
            let scope = node
                .parent
                .filter(|_| hangs)
                .map(|parent| self.tree.nodes[parent].id);
            let scope = scope.unwrap_or(node.id);
            let inside =
                target.is_some_and(|target| self.tree.is_within(self.tree.nodes[target].id, scope));
            if !inside {
                out.messages.push(message.clone());
            }
        }
    }

    pub(super) fn pointer_released(&mut self, button: PointerButton, out: &mut Outcome<M>) {
        self.interaction.buttons.set(button, false);
        if button == PointerButton::Primary && self.bar_drag.take().is_some() {
            out.consumed = true;
            self.move_scrollbars(out);
            self.update_hover(out);
            return;
        }
        let clicks = self.interaction.clicks.current();
        self.to_surface(out, |position, interaction| SurfaceEvent::PointerReleased {
            position,
            button,
            clicks,
            modifiers: interaction.modifiers,
        });
        if !self.interaction.buttons.any() {
            self.interaction.captured = None;
        }
        self.release_popups(out);
        if self
            .interaction
            .press
            .is_some_and(|press| press.button == button)
            && let Some(press) = self.interaction.press.take()
        {
            self.end_press(&press, out);
        }
        self.update_hover(out);
    }

    fn end_press(&mut self, press: &Press, out: &mut Outcome<M>) {
        if self.carrying.is_some() {
            self.drop_carried(out);
            return;
        }
        let position = self.interaction.pointer.unwrap_or(press.last);
        let target = hit(&self.tree, position).map(|index| self.tree.nodes[index].id);
        let still_over = target.is_some_and(|target| self.tree.is_within(target, press.id));
        let Some(node) = self.tree.find(press.id) else {
            return;
        };
        out.consumed = true;
        out.redraw |= node.sensitivity.contains(State::Pressed);
        if press.dragging {
            let drag = self.drag_event(node, press, DragPhase::End, position);
            out.messages.extend(react(node, |h| h.drag.as_ref(), drag));
        } else if still_over {
            let click = self.click_at(node, position);
            out.messages.extend(click_message(node, press, click));
            if press.button == PointerButton::Primary {
                out.send(self.sent_by(press.id));
                self.dismiss_after(press.id, out);
            }
        }
        self.release_field(press.id, out);
    }

    pub(super) fn click_at(&self, node: &Node<M>, position: Point) -> Click {
        Click {
            position,
            bounds: node.place.window_rect(),
            modifiers: self.interaction.modifiers,
        }
    }

    fn continue_drag(&mut self, position: Point, out: &mut Outcome<M>) {
        if self.carrying.is_some() {
            self.carry_to(position, out);
            return;
        }
        if self.drag_field(position, out) {
            return;
        }
        let press = self.interaction.press;
        let slider = press
            .filter(|press| press.button == PointerButton::Primary && self.is_adjustable(press.id));
        if let Some(press) = slider {
            self.slide_to(press.id, position, out);
            return;
        }
        let Some(mut press) = self.interaction.press else {
            return;
        };
        let Some(node) = self.tree.find(press.id) else {
            return;
        };
        let draggable = node.handlers.as_ref().is_some_and(|h| h.can_be_dragged());
        let far = press.dragging || press.origin.distance(position) >= DRAG_THRESHOLD;
        if !draggable || !far || press.button != PointerButton::Primary {
            return;
        }
        if !press.dragging && self.pick_up(&press, out) {
            press.dragging = true;
            self.interaction.press = Some(press);
            return;
        }
        let Some(node) = self.tree.find(press.id) else {
            return;
        };
        let phase = if press.dragging {
            DragPhase::Move
        } else {
            DragPhase::Start
        };
        let drag = self.drag_event(node, &press, phase, position);
        out.messages.extend(react(node, |h| h.drag.as_ref(), drag));
        out.consumed = true;
        press.dragging = true;
        press.last = position;
        self.interaction.press = Some(press);
    }

    fn drag_event(&self, node: &Node<M>, press: &Press, phase: DragPhase, position: Point) -> Drag {
        Drag {
            phase,
            origin: press.origin,
            position,
            delta: position - press.last,
            bounds: node.place.window_rect(),
            modifiers: self.interaction.modifiers,
        }
    }

    /// Forgets the press; a drag is told that it did not end well. Returns whether there was one.
    pub(super) fn cancel_press(&mut self, tree: Option<&Tree<M>>, out: &mut Outcome<M>) -> bool {
        let Some(press) = self.interaction.press.take() else {
            return false;
        };
        if self.cancel_carry(out) {
            return true;
        }
        out.redraw = true;
        if let Some(node) = tree.unwrap_or(&self.tree).find(press.id)
            && press.dragging
        {
            let drag = self.drag_event(node, &press, DragPhase::Cancel, press.last);
            out.messages.extend(react(node, |h| h.drag.as_ref(), drag));
        }
        press.dragging
    }

    pub(super) fn files_dropped(&mut self, paths: Vec<PathBuf>, out: &mut Outcome<M>) {
        let Some(target) = self.target() else {
            return;
        };
        if self.tree.nodes[target].surface().is_some() {
            self.to_surface(out, |position, _| SurfaceEvent::FilesDropped {
                paths,
                position,
            });
            return;
        }
        if let Some(node) = self.responder(target, |handlers| handlers.files.is_some()) {
            let position = self.interaction.pointer.unwrap_or_default();
            let drop = FileDrop { paths, position };
            out.send(react(node, |h| h.files.as_ref(), drop));
        }
    }

    /// Sends an event to the page under the pointer or holding it, if any.
    pub(super) fn to_surface(
        &self,
        out: &mut Outcome<M>,
        event: impl FnOnce(Point, &super::interaction::Interaction) -> SurfaceEvent,
    ) {
        let interaction = &self.interaction;
        let holder: Option<ElementId> = interaction
            .captured
            .or_else(|| interaction.hovered.first().copied());
        let node = holder.and_then(|id| self.tree.find(id));
        if let (Some(node), Some(position)) = (node, interaction.pointer)
            && let Some(surface) = node.surface()
            && !node.flags.disabled
            && let Some(local) = node.place.transform.invert(position)
        {
            let rect = node.place.rect;
            let position = Point::new(local.x - rect.x, local.y - rect.y);
            out.pass(surface, event(position, interaction));
        }
    }
}

fn click_message<M: Clone>(node: &Node<M>, press: &Press, click: Click) -> Option<M> {
    match press.button {
        PointerButton::Middle => react(node, |h| h.middle_click.as_ref(), click),
        // The second click of a pair, and the fourth, and so on.
        _ if press.clicks.is_multiple_of(2) => {
            let double = react(node, |h| h.double_click.as_ref(), click);
            double.or_else(|| react(node, |h| h.click.as_ref(), click))
        }
        _ => react(node, |h| h.click.as_ref(), click),
    }
}

/// The message of `node` for an interaction, if it has one.
pub(super) fn react<M: Clone, E>(
    node: &Node<M>,
    pick: impl FnOnce(&Handlers<M>) -> Option<&crate::element::Reaction<M, E>>,
    event: E,
) -> Option<M> {
    let handlers = node.handlers.as_ref()?;
    pick(handlers).map(|reaction| reaction.message(event))
}
