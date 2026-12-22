use super::{JUMP, Scroll};
use crate::element::{ElementId, Wheel};
use crate::geometry::Point;
use crate::input::{Key, KeyInput, Modifiers, WheelDelta};
use crate::motion::Motion;
use crate::time::Time;
use crate::tree::Node;
use crate::ui::Ui;
use crate::ui::press::react;
use crate::ui::response::{Outcome, SurfaceEvent};

/// The element that the current gesture scrolls. It keeps it when it reaches its end: otherwise
/// what is around would start moving.
#[derive(Clone, Copy, Debug)]
pub(in crate::ui) struct WheelLatch {
    id: ElementId,
    sideways: bool,
    at: Time,
}

/// A pause this long, in milliseconds, ends a gesture.
const PAUSE: f64 = 160.0;
/// Pixels moved by the up and down keys.
const STEP: f32 = 40.0;

impl<M: Clone + 'static> Ui<M> {
    pub(in crate::ui) fn wheel(&mut self, delta: WheelDelta, out: &mut Outcome<M>) {
        let Some(target) = self.target() else {
            return;
        };
        let (precise, delta) = (delta.is_precise(), delta.pixels());
        if self.tree.nodes[target].surface().is_some() {
            self.to_surface(out, |position, interaction| SurfaceEvent::Wheel {
                position,
                delta,
                precise,
                modifiers: interaction.modifiers,
            });
            return;
        }
        // A wheel turned with Shift goes sideways. Touchpads know better.
        let shifted = self.interaction.modifiers.shift && !precise && delta.x.abs() <= 0.0;
        let delta = if shifted {
            Point::new(delta.y, delta.x)
        } else {
            delta
        };
        if precise && self.swipe(target, delta, out) {
            return;
        }
        let wheel = Wheel {
            position: self.interaction.pointer.unwrap_or_default(),
            delta,
            precise,
            modifiers: self.interaction.modifiers,
        };
        let path: Vec<ElementId> = self.tree.reach(target).map(|node| node.id).collect();
        let latched = self.latched(&path, delta);
        for id in path {
            let by = self.tree.find(id).map(|node| scrollable_part(node, delta));
            let by = by.unwrap_or_default();
            let turn = latched.is_none_or(|latched| latched == id);
            if turn && self.scroll_by(id, by, precise, latched.is_some()) {
                out.consumed = true;
                out.redraw = true;
                let sideways = is_sideways(delta);
                self.latch = Some(WheelLatch {
                    id,
                    sideways,
                    at: self.now,
                });
                return;
            }
            // An element that scrolls and listens is told about what it cannot scroll.
            let Some(node) = self.tree.find(id) else {
                continue;
            };
            if latched.is_none() && node.handlers.as_ref().is_some_and(|h| h.wheel.is_some()) {
                if !node.flags.disabled {
                    out.send(react(node, |h| h.wheel.as_ref(), wheel));
                }
                return;
            }
        }
    }

    /// Pages and boards know the touchpads of every system by the same sign: a wheel turned with
    /// Control, whose hundred pixels multiply the size by 2.7.
    pub(in crate::ui) fn pinch(&mut self, growth: f32, out: &mut Outcome<M>) {
        const PIXELS: f32 = 100.0;
        // Fingers brought together cannot make anything vanish at once.
        let turn = PIXELS * growth.max(-0.9).ln_1p();
        let held = self.interaction.modifiers;
        self.interaction.modifiers.control = true;
        self.wheel(WheelDelta::Pixels { x: 0.0, y: turn }, out);
        self.interaction.modifiers = held;
    }

    /// Something has just scrolled: what follows belongs to the same gesture.
    pub(super) fn is_scrolling(&self) -> bool {
        self.latch
            .is_some_and(|latch| self.now.since(latch.at) < PAUSE)
    }

    fn latched(&self, path: &[ElementId], delta: Point) -> Option<ElementId> {
        let latch = self
            .latch
            .filter(|latch| self.now.since(latch.at) < PAUSE)?;
        let same = path.contains(&latch.id) && latch.sideways == is_sideways(delta);
        same.then_some(latch.id)
    }

    /// Returns whether the element takes the movement for itself.
    fn scroll_by(&mut self, id: ElementId, by: Point, precise: bool, latched: bool) -> bool {
        let pace = self.pace();
        let Some(scroll) = self.memory.get_mut::<Scroll>(id) else {
            return false;
        };
        if by == Point::default() || !(latched || scroll.can_move(by)) {
            return false;
        }
        let (from, motion) = if precise {
            (scroll.position(pace.now), Motion::Instant)
        } else {
            (scroll.goal(), pace.of(JUMP))
        };
        scroll.move_to(from + by, motion, pace.now);
        true
    }

    /// Keys nobody wanted move the closest content that scrolls.
    pub(in crate::ui) fn scroll_with_keys(&mut self, input: &KeyInput, out: &mut Outcome<M>) {
        let back = input.modifiers == Modifiers::SHIFT && input.key == Key::Space;
        if input.modifiers != Modifiers::NONE && !back {
            return;
        }
        let origin = self.tree.nodes.get(self.key_origin());
        let Some(origin) = origin.map(|node| node.id) else {
            return;
        };
        for id in self.scrollers_around(origin) {
            let Some(port) = self.memory.get::<Scroll>(id).map(|scroll| scroll.port) else {
                continue;
            };
            // A little of what was seen stays, to find one's way.
            let page = port.height * 0.875;
            let by = match &input.key {
                Key::ArrowUp => -STEP,
                Key::ArrowDown => STEP,
                Key::PageUp => -page,
                Key::Space if back => -page,
                Key::PageDown | Key::Space => page,
                Key::Home => f32::MIN,
                Key::End => f32::MAX,
                _ => return,
            };
            if self.scroll_by(id, Point::new(0.0, by), false, false) {
                out.consumed = true;
                out.redraw = true;
                return;
            }
        }
    }
}

pub(super) fn is_sideways(delta: Point) -> bool {
    delta.x.abs() > delta.y.abs()
}

/// The movement of the content, along the main direction of the gesture only: a list does not
/// slip while two fingers swipe sideways to change space.
fn scrollable_part<M>(node: &Node<M>, delta: Point) -> Point {
    let layout = &node.style.layout;
    match (layout.scrolls_x(), layout.scrolls_y()) {
        (true, true) => Point::new(-delta.x, -delta.y),
        (true, false) if is_sideways(delta) => Point::new(-delta.x, 0.0),
        (false, true) if !is_sideways(delta) => Point::new(0.0, -delta.y),
        _ => Point::default(),
    }
}
