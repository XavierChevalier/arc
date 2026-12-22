//! When the loop has something to do although nothing happened.

use solstice_ui::{Time, Wake};

/// Chromium expects to be called about thirty times per second while it has pages.
const PULSE: f64 = 33.0;
/// For what depends on time passing: archives, feeds, downloads.
const TICK: f64 = 5_000.0;

#[derive(Debug)]
pub(super) struct Schedule {
    /// When Chromium asked to be called.
    asked: Option<Time>,
    last_pulse: Time,
    last_tick: Time,
}

impl Schedule {
    pub(super) fn new(now: Time) -> Self {
        Self {
            asked: Some(now),
            last_pulse: now,
            last_tick: now,
        }
    }

    /// The last wish of the engine replaces the previous ones.
    pub(super) fn engine_wants(&mut self, at: Time) {
        self.asked = Some(at);
    }

    /// Whether the engine must be called now; if so, it is considered done.
    pub(super) fn take_engine_turn(&mut self, now: Time, has_pages: bool) -> bool {
        let due = self.engine_turn(has_pages).is_some_and(|at| at <= now);
        if due {
            self.asked = None;
            self.last_pulse = now;
        }
        due
    }

    pub(super) fn take_tick(&mut self, now: Time) -> bool {
        let due = self.last_tick + TICK <= now;
        if due {
            self.last_tick = now;
        }
        due
    }

    pub(super) fn next(&self, has_pages: bool) -> Wake {
        let engine = self.engine_turn(has_pages).map_or(Wake::Idle, Wake::At);
        engine.or_sooner(Wake::At(self.last_tick + TICK))
    }

    fn engine_turn(&self, has_pages: bool) -> Option<Time> {
        let pulse = has_pages.then(|| self.last_pulse + PULSE);
        match (self.asked, pulse) {
            (Some(asked), Some(pulse)) => Some(if asked < pulse { asked } else { pulse }),
            (asked, pulse) => asked.or(pulse),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(millis: f64) -> Time {
        Time::from_millis(millis)
    }

    /// The engine asks for its first turn at once.
    fn started() -> Schedule {
        let mut schedule = Schedule::new(at(0.0));
        assert!(schedule.take_engine_turn(at(0.0), false));
        schedule
    }

    #[test]
    fn the_engine_is_called_when_it_asks() {
        let mut schedule = started();
        schedule.engine_wants(at(20.0));
        assert_eq!(schedule.next(false), Wake::At(at(20.0)));
        assert!(!schedule.take_engine_turn(at(19.0), false));
        assert!(schedule.take_engine_turn(at(20.0), false));
        assert!(!schedule.take_engine_turn(at(1_000.0), false));
    }

    #[test]
    fn its_last_wish_replaces_the_others() {
        let mut schedule = started();
        schedule.engine_wants(at(5.0));
        schedule.engine_wants(at(900.0));
        assert!(!schedule.take_engine_turn(at(100.0), false));
    }

    #[test]
    fn it_is_called_regularly_while_there_are_pages() {
        let mut schedule = started();
        schedule.engine_wants(at(900.0));
        assert_eq!(schedule.next(true), Wake::At(at(PULSE)));
        assert!(schedule.take_engine_turn(at(PULSE), true));
        assert!(!schedule.take_engine_turn(at(PULSE + 1.0), true));
    }

    #[test]
    fn without_pages_only_the_tick_remains() {
        let mut schedule = started();
        assert_eq!(schedule.next(false), Wake::At(at(TICK)));
        assert!(schedule.take_tick(at(TICK)));
        assert!(!schedule.take_tick(at(TICK + 1.0)));
        assert_eq!(schedule.next(false), Wake::At(at(2.0 * TICK)));
    }
}
