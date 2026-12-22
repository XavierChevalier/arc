//! Explanations shown when the pointer rests on an element, or when the keyboard reaches it.

use super::Ui;
use super::response::Outcome;
use crate::element::{Element, ElementId, Presence, text};
use crate::motion::FADE;
use crate::scene::Color;
use crate::style::{Align, LayoutStyle, PaintStyle, Side, TextStyle};
use crate::time::{Time, Wake};
use crate::tree::Node;
use accesskit::Role;

/// How long the pointer rests before the tooltip shows.
const DELAY: f64 = 550.0;
/// Going from one tooltip to the next does not wait again.
const WARMTH: f64 = 250.0;
const GAP: f32 = 6.0;
/// Above everything.
const LAYER: i16 = i16::MAX;

/// Kept for the element the pointer rests on.
struct Rest {
    show_at: Time,
}

/// Builds the box around the words of a tooltip.
pub(super) type TooltipView<M> = Box<dyn Fn(&str) -> Element<M>>;

#[derive(Debug, Default)]
pub(super) struct TooltipState {
    /// The element with a tooltip that has the attention.
    target: Option<ElementId>,
    last_seen: Option<Time>,
}

impl<M: Clone + 'static> Ui<M> {
    /// Changes the look of tooltips. The toolkit takes care of when and where.
    pub fn set_tooltip_view(&mut self, view: impl Fn(&str) -> Element<M> + 'static) {
        self.tooltip_view = Box::new(view);
    }

    /// Follows the pointer, or the focus while the keyboard is in use.
    pub(super) fn sync_tooltip(&mut self, out: &mut Outcome<M>) {
        let target = self.tooltip_target();
        if target == self.tooltip.target {
            return;
        }
        self.dismiss_tooltip(out);
        self.tooltip.target = target;
        if let Some(id) = target {
            let warm = self.tooltip.last_seen;
            let warm = warm.is_some_and(|seen| self.now.since(seen) <= WARMTH);
            let delay = if warm { 0.0 } else { DELAY };
            let show_at = self.now + delay;
            self.memory.insert(id, Rest { show_at });
        }
    }

    fn tooltip_target(&self) -> Option<ElementId> {
        let explained = |id: &ElementId| {
            let node = self.tree.find(*id)?;
            // What it opened says more than the explanation.
            (node.tooltip.is_some() && !node.flags.open).then_some(node.id)
        };
        let focus = &self.interaction.focus;
        let focused = focus.current.filter(|_| focus.by_keyboard);
        let mut hovered = self.interaction.hovered.iter();
        let hovered = hovered.find_map(explained);
        hovered.or_else(|| explained(&focused?))
    }

    /// Hides the tooltip until the attention goes elsewhere.
    pub(super) fn dismiss_tooltip(&mut self, out: &mut Outcome<M>) {
        let Some(target) = self.tooltip.target else {
            return;
        };
        if self.visible_tooltip().is_some() {
            out.redraw = true;
            self.tooltip.last_seen = Some(self.now);
        }
        self.memory.remove::<Rest>(target);
    }

    fn resting(&self) -> Option<&Rest> {
        self.memory.get::<Rest>(self.tooltip.target?)
    }

    /// When the tooltip will need a frame.
    pub(super) fn tooltip_wake(&self) -> Wake {
        match self.resting() {
            Some(rest) if rest.show_at > self.now => Wake::At(rest.show_at),
            // Its time has come since the last frame.
            Some(_) if !self.tooltip_shown => Wake::Now,
            _ => Wake::Idle,
        }
    }

    fn explained(&self) -> Option<&Node<M>> {
        self.resting().filter(|rest| rest.show_at <= self.now)?;
        self.tree.find(self.tooltip.target?)
    }

    /// The words on display.
    pub(crate) fn visible_tooltip(&self) -> Option<&str> {
        self.explained()?.tooltip.as_deref()
    }

    /// The tooltip to add to the next frame, next to its element as it is in the last one.
    pub(super) fn tooltip_element(&self) -> Option<Element<M>> {
        let target = self.explained()?;
        let bounds = target.place.window_rect();
        let bubble = (self.tooltip_view)(target.tooltip.as_deref()?)
            .key(("tooltip", target.id.0))
            .role(Role::Tooltip)
            .layer(LAYER)
            .anchored_to(bounds, Side::Below, Align::Center, GAP)
            .ignore_pointer();
        Some(if bubble.motion.is_some() {
            bubble
        } else {
            bubble.presence(Presence::fade(), FADE)
        })
    }
}

pub(super) fn default_view<M>(words: &str) -> Element<M> {
    text(words.to_owned())
        .font(12.0, 16.0)
        .color(Color::WHITE)
        .fill(Color::BLACK.alpha(0.85))
        .radius(6.0)
        .padding_x(8.0)
        .padding_y(4.0)
        .max_width(280.0)
}
