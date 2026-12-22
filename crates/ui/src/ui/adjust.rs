//! Sliders.

use super::Ui;
use super::response::Outcome;
use crate::element::{Adjust, Adjustable, ElementId};
use crate::geometry::Point;
use crate::input::{Key, KeyInput, Modifiers};

/// How many steps Page Up and Page Down are worth.
const LEAP: f32 = 10.0;

impl<M: Clone + 'static> Ui<M> {
    fn adjust(&self, id: ElementId) -> Option<&Adjust<M>> {
        let node = self.tree.find(id).filter(|node| !node.flags.disabled)?;
        node.handlers.as_ref()?.adjust.as_ref()
    }

    pub(super) fn is_adjustable(&self, id: ElementId) -> bool {
        self.adjust(id).is_some()
    }

    fn set_value(
        &self,
        id: ElementId,
        pick: impl FnOnce(&Adjustable) -> f32,
        out: &mut Outcome<M>,
    ) {
        let Some(adjust) = self.adjust(id) else {
            return;
        };
        let value = pick(&adjust.value);
        out.consumed = true;
        // Saying the same thing again would be noise.
        if (value - adjust.value.value).abs() > f32::EPSILON {
            out.send(Some((adjust.make)(value)));
        }
    }

    /// Gives a slider the value under the pointer.
    pub(super) fn slide_to(&self, id: ElementId, position: Point, out: &mut Outcome<M>) {
        let Some(node) = self.tree.find(id) else {
            return;
        };
        let Some(local) = node.place.transform.invert(position) else {
            return;
        };
        let rect = node.place.rect;
        self.set_value(
            id,
            |value| {
                let length = (rect.width - 2.0 * value.inset).max(1.0);
                value.at_share((local.x - rect.x - value.inset) / length)
            },
            out,
        );
    }

    /// Changes the value by a number of steps.
    pub(super) fn nudge(&self, id: ElementId, steps: f32, out: &mut Outcome<M>) {
        self.set_value(
            id,
            |value| value.round(value.value + steps * value.step),
            out,
        );
    }

    pub(super) fn assign(&self, id: ElementId, value: f32, out: &mut Outcome<M>) {
        self.set_value(id, |adjustable| adjustable.round(value), out);
    }

    /// Returns whether the key belongs to a slider.
    pub(super) fn slider_key(&self, input: &KeyInput, out: &mut Outcome<M>) -> bool {
        let Some(id) = self.focused_id().filter(|id| self.is_adjustable(*id)) else {
            return false;
        };
        if input.modifiers != Modifiers::NONE {
            return false;
        }
        match input.key {
            Key::ArrowLeft | Key::ArrowDown => self.nudge(id, -1.0, out),
            Key::ArrowRight | Key::ArrowUp => self.nudge(id, 1.0, out),
            Key::PageDown => self.nudge(id, -LEAP, out),
            Key::PageUp => self.nudge(id, LEAP, out),
            Key::Home => self.assign(id, f32::MIN, out),
            Key::End => self.assign(id, f32::MAX, out),
            _ => return false,
        }
        true
    }
}
