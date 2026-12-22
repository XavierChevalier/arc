//! When the loop has something to do although nothing happened.

use solstice_ui::{Time, Wake};

/// Chromium keeps some of its delayed jobs to itself. While something happens it is called this
/// often, so that nobody feels one of them being late.
const PULSE: f64 = 33.0;
/// When nothing happened to it for this long, it is at rest.
const CALM: f64 = 1_000.0;
/// Then it asks when it has something to do. This is only for what it would have forgotten.
const PULSE_AT_REST: f64 = 1_000.0;
/// For what depends on time passing: archives, feeds, downloads.
const TICK: f64 = 5_000.0;
/// Wishes this close are granted together.
const TOGETHER: f64 = 1.0;

#[derive(Debug)]
pub(super) struct Schedule {
    /// When Chromium, or something that speaks for it, asked to be called. A wish does not replace
    /// the others: those come from several threads, and none says that it knows of the rest.
    wishes: Vec<Time>,
    last_pulse: Time,
    /// When something last happened to the engine.
    last_stir: Time,
    /// Something happened since the last turn.
    is_stirred: bool,
    last_tick: Time,
}

impl Schedule {
    pub(super) fn new(now: Time) -> Self {
        Self {
            wishes: vec![now],
            last_pulse: now,
            last_stir: now,
            is_stirred: false,
            last_tick: now,
        }
    }

    pub(super) fn engine_wants(&mut self, at: Time) {
        let is_granted = |wish: &Time| *wish >= at && wish.since(at) < TOGETHER;
        if !self.wishes.iter().any(is_granted) {
            self.wishes.push(at);
        }
    }

    /// The engine was asked something, or had something to say: more is likely to follow.
    pub(super) fn stir_engine(&mut self) {
        self.is_stirred = true;
    }

    /// Whether the engine must be called now; if so, it is considered done.
    pub(super) fn take_engine_turn(&mut self, now: Time, has_pages: bool) -> bool {
        if std::mem::take(&mut self.is_stirred) {
            self.last_stir = now;
        }
        let due = self.engine_turn(has_pages).is_some_and(|at| at <= now);
        if due {
            self.wishes.retain(|wish| *wish > now);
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
        let is_calm = !self.is_stirred && self.last_pulse.since(self.last_stir) >= CALM;
        let pace = if is_calm { PULSE_AT_REST } else { PULSE };
        let pulse = has_pages.then(|| self.last_pulse + pace);
        let sooner = |a: Time, b: Time| if b < a { b } else { a };
        self.wishes.iter().copied().chain(pulse).reduce(sooner)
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
    fn each_of_its_wishes_is_granted_whatever_their_order() {
        let mut schedule = started();
        for wish in [5.0, 900.0, 60.0] {
            schedule.engine_wants(at(wish));
        }
        for wish in [5.0, 60.0, 900.0] {
            assert_eq!(schedule.next(false), Wake::At(at(wish)));
            assert!(schedule.take_engine_turn(at(wish), false));
        }
        assert_eq!(schedule.next(false), Wake::At(at(TICK)));
    }

    #[test]
    fn it_is_called_often_while_things_happen_to_its_pages_and_seldom_afterwards() {
        let mut schedule = started();
        assert_eq!(schedule.next(true), Wake::At(at(PULSE)));
        let turns = |schedule: &mut Schedule, from: i32, to: i32| {
            let millis = from..to;
            millis
                .filter(|now| schedule.take_engine_turn(at(f64::from(*now)), true))
                .count()
        };
        assert!((25..=31).contains(&turns(&mut schedule, 0, 1_000)));
        turns(&mut schedule, 1_000, 2_000);
        assert!(turns(&mut schedule, 2_000, 12_000) <= 11);

        schedule.stir_engine();
        assert!((25..=31).contains(&turns(&mut schedule, 12_000, 13_000)));
    }

    #[test]
    fn at_rest_it_is_called_as_soon_as_something_happens() {
        let mut schedule = started();
        for now in 1..4_000 {
            schedule.take_engine_turn(at(f64::from(now)), true);
        }
        assert!(!schedule.take_engine_turn(at(4_000.0), true));
        schedule.stir_engine();
        assert!(schedule.take_engine_turn(at(4_034.0), true));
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
