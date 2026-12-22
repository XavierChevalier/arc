//! Two fingers going sideways. Most systems do not tell when the fingers are lifted: a pause does.

use super::wheel::is_sideways;
use crate::element::{ElementId, Reaction, Swipe};
use crate::geometry::Point;
use crate::time::{Time, Wake};
use crate::tree::Index;
use crate::ui::Ui;
use crate::ui::response::{Outcome, SurfaceEvent};
use std::collections::VecDeque;

/// Without a movement for this long, in milliseconds, the fingers are gone or at rest.
const PAUSE: f64 = 90.0;
/// The speed is measured over the end of the gesture, in milliseconds.
const RECENT: f64 = 80.0;

/// The swipe going on.
pub(in crate::ui) struct Swiping<M> {
    id: ElementId,
    /// The element may vanish before the end, which must be told all the same.
    report: Reaction<M, Swipe>,
    /// The latest movements, oldest first.
    moves: VecDeque<(Time, f32)>,
}

impl<M: Clone + 'static> Swiping<M> {
    fn follow(&mut self, distance: f32, now: Time) {
        self.moves.push_back((now, distance));
        while self
            .moves
            .front()
            .is_some_and(|(at, _)| now.since(*at) > RECENT)
        {
            self.moves.pop_front();
        }
    }

    fn last(&self) -> Time {
        self.moves.back().map_or(Time::ZERO, |(at, _)| *at)
    }

    fn velocity(&self) -> f32 {
        let Some((first, _)) = self.moves.front() else {
            return 0.0;
        };
        let elapsed = self.last().since(*first);
        // The first movement happened before the first moment.
        let distance: f32 = self.moves.iter().skip(1).map(|(_, by)| by).sum();
        if elapsed > 0.0 {
            distance * 1000.0 / elapsed as f32
        } else {
            0.0
        }
    }
}

impl<M: Clone + 'static> Ui<M> {
    /// Returns whether the movement belongs to a swipe.
    pub(super) fn swipe(&mut self, target: Index, delta: Point, out: &mut Outcome<M>) -> bool {
        let distance = -delta.x;
        let now = self.now;
        // The system goes on alone, but the end was told: what is left belongs to nobody.
        if self.coasting.take_if(|at| now.since(*at) < PAUSE).is_some() {
            self.coasting = Some(now);
            return true;
        }
        self.coasting = None;
        // A finger never goes perfectly straight: once begun, a swipe keeps every movement.
        let current = self.swiping.as_mut();
        let current = current.filter(|swiping| now.since(swiping.last()) < PAUSE);
        if let Some(swiping) = current {
            swiping.follow(distance, now);
            out.send(Some(swiping.report.message(Swipe::Moved(distance))));
            return true;
        }
        self.end_swipe(out);
        if !is_sideways(delta) || self.is_scrolling() {
            return false;
        }
        let listener = self.responder(target, |handlers| handlers.swipe.is_some());
        let begun = listener.and_then(|node| {
            let report = node.handlers.as_ref()?.swipe.clone()?;
            Some((node.id, report))
        });
        let Some((id, report)) = begun else {
            return false;
        };
        out.send(Some(report.message(Swipe::Moved(distance))));
        self.swiping = Some(Swiping {
            id,
            report,
            moves: VecDeque::from([(now, distance)]),
        });
        true
    }

    pub(in crate::ui) fn fingers_resting(&mut self, resting: bool, out: &mut Outcome<M>) {
        self.to_surface(out, |_, _| SurfaceEvent::FingersResting(resting));
        if resting {
            self.coasting = None;
        } else if self.swiping.is_some() {
            self.end_swipe(out);
            self.coasting = Some(self.now);
        }
    }

    /// Ends the swipe once the fingers have stopped, or asks to be woken up then.
    pub(in crate::ui) fn watch_swipe(&mut self, out: &mut Outcome<M>) {
        let Some(swiping) = &self.swiping else {
            return;
        };
        let end = swiping.last() + PAUSE;
        let gone = !self.tree.contains(swiping.id);
        if gone || self.now >= end {
            self.end_swipe(out);
        } else {
            self.scheduled = self.scheduled.or_sooner(Wake::At(end));
        }
    }

    fn end_swipe(&mut self, out: &mut Outcome<M>) {
        if let Some(swiping) = self.swiping.take() {
            let end = Swipe::Ended(swiping.velocity());
            out.messages.push(swiping.report.message(end));
        }
    }
}
