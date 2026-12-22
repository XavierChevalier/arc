//! Things picked up in one element and dropped in another.

mod edges;
mod lifted;
mod rest;

pub use lifted::Lift;
pub(super) use lifted::Lifted;

use super::Ui;
use super::hover::hit;
use super::interaction::Press;
use super::response::Outcome;
use crate::element::{
    Drag, DragPhase, Element, ElementId, ElementKey, LetGo, Reaction, Spot, Transfer,
};
use crate::geometry::Point;
use crate::motion::FADE;
use crate::scene::Scene;
use crate::time::Time;
use crate::tree::Node;
use rest::Resting;
use std::any::Any;
use std::rc::Rc;

/// What the pointer carries. It outlives the element it was taken from: the view is free to move
/// it or to remove it on the way.
pub(super) struct Carrying<M> {
    pub source: ElementId,
    key: Option<ElementKey>,
    payload: Rc<dyn Any>,
    /// Follows the gesture on behalf of the source.
    report: Option<Reaction<M, Drag>>,
    let_go: Option<LetGo<M>>,
    pub over: Option<ElementId>,
    origin: Point,
    last: Point,
    lifted: Lifted,
    /// When the content under the pointer last moved because of its position near an edge.
    scrolled: Option<Time>,
    resting: Option<Resting>,
}

impl<M: Clone + 'static> Ui<M> {
    /// Changes what a picked up element looks like.
    pub fn set_lift(&mut self, lift: Lift) {
        self.lift = lift;
    }

    /// Picks the pressed element up, if it can be.
    pub(super) fn pick_up(&mut self, press: &Press, out: &mut Outcome<M>) -> bool {
        let Some(index) = self.tree.index.get(&press.id).copied() else {
            return false;
        };
        let node = &self.tree.nodes[index];
        let transfer = transfer(node);
        let Some(payload) = transfer.and_then(|transfer| transfer.payload.clone()) else {
            return false;
        };
        let report = node
            .handlers
            .as_ref()
            .and_then(|handlers| handlers.drag.clone());
        let let_go = transfer.and_then(|transfer| transfer.let_go.clone());
        let key = node.key.clone();
        self.carrying = Some(Carrying {
            source: press.id,
            key,
            payload,
            report,
            let_go,
            over: None,
            origin: press.origin,
            last: press.origin,
            lifted: self.lift_up(index, press.origin),
            scrolled: None,
            resting: None,
        });
        self.landing = None;
        self.report_carry(DragPhase::Start, press.origin, out);
        self.carry_to(self.interaction.pointer.unwrap_or(press.origin), out);
        true
    }

    /// Follows the pointer and tells who is below.
    pub(super) fn carry_to(&mut self, position: Point, out: &mut Outcome<M>) {
        let pace = self.pace();
        let Some(carrying) = &mut self.carrying else {
            return;
        };
        carrying.lifted.follow(position - carrying.origin, pace);
        self.report_carry(DragPhase::Move, position, out);
        self.point_at_target(out);
        self.tell_target(out, Transfer::hovered);
        out.redraw = true;
        out.consumed = true;
    }

    fn report_carry(&mut self, phase: DragPhase, position: Point, out: &mut Outcome<M>) {
        let Some(carrying) = &mut self.carrying else {
            return;
        };
        let drag = Drag {
            phase,
            origin: carrying.origin,
            position,
            delta: position - carrying.last,
            bounds: carrying.lifted.bounds,
            modifiers: self.interaction.modifiers,
        };
        carrying.last = position;
        out.send(carrying.report.as_ref().map(|report| report.message(drag)));
    }

    /// Finds who is below, after a move of the pointer or of the content.
    pub(super) fn point_at_target(&mut self, out: &mut Outcome<M>) {
        let Some(carrying) = &self.carrying else {
            return;
        };
        let position = self.interaction.pointer.unwrap_or(carrying.last);
        let below = hit(&self.tree, position);
        let resting = self.resting_place(carrying, below);
        let mut path = below.into_iter().flat_map(|index| self.tree.reach(index));
        let wants = |node: &&Node<M>| {
            let accepts = transfer(node).is_some_and(|t| t.accepts(carrying.payload.as_ref()));
            accepts && !node.flags.disabled
        };
        let target = path.find(wants).map(|node| node.id);
        drop(path);
        let same = target == carrying.over;
        if let Some(carrying) = &mut self.carrying {
            carrying.resting = resting;
        }
        if same {
            return;
        }
        out.redraw = true;
        self.leave_target(out);
        if let Some(carrying) = &mut self.carrying {
            carrying.over = target;
        }
    }

    pub(super) fn leave_target(&mut self, out: &mut Outcome<M>) {
        let left = self
            .carrying
            .as_mut()
            .and_then(|carrying| carrying.over.take());
        let left = left.and_then(|id| self.tree.find(id)).and_then(transfer);
        out.messages
            .extend(left.and_then(|transfer| transfer.leave.clone()));
    }

    fn tell_target(
        &self,
        out: &mut Outcome<M>,
        message: fn(&Transfer<M>, &dyn Any, Spot) -> Option<M>,
    ) -> bool {
        let Some(carrying) = &self.carrying else {
            return false;
        };
        let message = self
            .spot(carrying)
            .and_then(|(_, transfer, spot)| message(transfer, carrying.payload.as_ref(), spot));
        let told = message.is_some();
        out.send(message);
        told
    }

    /// Who would receive the payload, and where the pointer is over it.
    fn spot(&self, carrying: &Carrying<M>) -> Option<(ElementId, &Transfer<M>, Spot)> {
        let node = self.tree.find(carrying.over?)?;
        let spot = Spot {
            position: self.interaction.pointer.unwrap_or(carrying.last),
            bounds: node.place.window_rect(),
            modifiers: self.interaction.modifiers,
        };
        Some((node.id, transfer(node)?, spot))
    }

    /// What to show in the element below while the payload is over it.
    pub(super) fn drop_hint(&self) -> Option<(ElementId, Element<M>)> {
        let carrying = self.carrying.as_ref()?;
        let (id, transfer, spot) = self.spot(carrying)?;
        let hint = transfer.hint(carrying.payload.as_ref(), spot)?;
        Some((id, hint.ignore_pointer()))
    }

    pub(super) fn paint_drop_line(&self, scene: &mut Scene) {
        let target = self.carrying.as_ref().and_then(|carrying| {
            let (_, transfer, spot) = self.spot(carrying)?;
            Some((carrying, transfer, spot))
        });
        if let Some((carrying, transfer, spot)) = target {
            transfer.paint_line(carrying.payload.as_ref(), spot, scene);
        }
    }

    /// The button is released: whoever is below receives the payload.
    pub(super) fn drop_carried(&mut self, out: &mut Outcome<M>) {
        self.point_at_target(out);
        let accepted = self.tell_target(out, Transfer::dropped);
        if accepted {
            if let Some(carrying) = &mut self.carrying {
                carrying.over = None;
            }
        } else {
            self.leave_target(out);
        }
        self.put_down(DragPhase::End, accepted, out);
    }

    /// The user gives up. Returns whether something was carried.
    pub(super) fn cancel_carry(&mut self, out: &mut Outcome<M>) -> bool {
        self.leave_target(out);
        let carried = self.carrying.is_some();
        self.put_down(DragPhase::Cancel, false, out);
        carried
    }

    fn put_down(&mut self, phase: DragPhase, accepted: bool, out: &mut Outcome<M>) {
        let last = self.carrying.as_ref().map(|carrying| carrying.last);
        let position = self.interaction.pointer.or(last).unwrap_or_default();
        self.report_carry(phase, position, out);
        if let Some(carrying) = self.carrying.take() {
            if phase == DragPhase::End && !accepted {
                let throw = carrying.lifted.throw(position - carrying.origin, self.now);
                out.send(carrying.let_go.map(|make| make(throw)));
            }
            out.redraw = true;
            out.consumed = true;
            self.landing = Some(Landing {
                source: carrying.source,
                key: carrying.key,
                accepted,
                lifted: carrying.lifted,
            });
        }
    }
}

/// A lifted copy on its way to the place of the element it shows.
pub(super) struct Landing {
    source: ElementId,
    key: Option<ElementKey>,
    accepted: bool,
    lifted: Lifted,
}

impl<M: Clone + 'static> Ui<M> {
    /// Brings the lifted copy up to date once everything is in place.
    pub(super) fn move_lifted(&mut self, out: &mut Outcome<M>) {
        let pace = self.pace();
        if self.carrying.is_some() {
            self.scroll_near_edges(pace);
            self.point_at_target(out);
            self.tell_rested(out);
        }
        if let Some(carrying) = &self.carrying {
            self.moving |= !carrying.lifted.is_still(pace.now);
        }
        let Some(mut landing) = self.landing.take() else {
            return;
        };
        let destination = self.landing_place(&landing);
        match destination {
            Some(index) => landing
                .lifted
                .land(self.tree.nodes[index].place.window_rect(), pace),
            // It is somewhere this window does not show.
            None => landing.lifted.vanish(FADE, pace),
        }
        if !landing.lifted.is_still(pace.now) {
            if let Some(index) = destination {
                // Seen twice, it would look like a copy.
                self.tree.nodes[index].shown.opacity = 0.0;
            }
            self.moving = true;
            self.landing = Some(landing);
        }
    }

    /// The element that the copy stands for, wherever the view has put it.
    fn landing_place(&self, landing: &Landing) -> Option<usize> {
        let same = self.tree.index.get(&landing.source).copied();
        let same = same.filter(|index| !self.tree.nodes[*index].flags.leaving);
        let by_key = || {
            let key = landing.key.as_ref().filter(|_| landing.accepted)?;
            let mut order = self.tree.reading_order.iter().copied();
            order.find(|index| {
                let node = &self.tree.nodes[*index];
                node.key.as_ref() == Some(key) && !node.flags.leaving
            })
        };
        same.or_else(by_key)
    }

    pub(super) fn lifted(&self) -> Option<&Lifted> {
        let carried = self.carrying.as_ref().map(|carrying| &carrying.lifted);
        carried.or_else(|| self.landing.as_ref().map(|landing| &landing.lifted))
    }
}

fn transfer<M>(node: &Node<M>) -> Option<&Transfer<M>> {
    node.handlers.as_ref()?.transfer.as_deref()
}
