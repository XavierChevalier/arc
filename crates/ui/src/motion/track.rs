use super::Motion;
use super::spring::Body;
use crate::time::Time;
use std::array;

/// A hand that has not moved for this long, in milliseconds, has no speed to give.
const HAND_RESTS: f64 = 120.0;

/// A few numbers on their way to a goal, together.
///
/// Changing the goal on the way keeps the speed: nothing jumps and nothing stops dead.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Track<const N: usize> {
    /// Relative to the goal, when it was set.
    start: [Body; N],
    goal: [f32; N],
    since: Time,
    motion: Motion,
    hand: Option<Hand<N>>,
    /// Closer than this to the goal, nobody sees the difference.
    precision: f32,
}

/// How a hand moves the goal.
#[derive(Clone, Copy, Debug)]
struct Hand<const N: usize> {
    goal: [f32; N],
    at: Time,
    velocity: [f64; N],
}

impl<const N: usize> Track<N> {
    pub(crate) fn at_rest(values: [f32; N], precision: f32) -> Self {
        Self {
            start: [Body::default(); N],
            goal: values,
            since: Time::ZERO,
            motion: Motion::Instant,
            hand: None,
            precision,
        }
    }

    pub(crate) fn goal(&self) -> [f32; N] {
        self.goal
    }

    #[expect(
        clippy::float_cmp,
        reason = "asks whether the goal is a new one, however close"
    )]
    pub(crate) fn is_aimed_at(&self, goal: [f32; N]) -> bool {
        self.goal == goal
    }

    pub(crate) fn aim(&mut self, goal: [f32; N], motion: Motion, now: Time) {
        if motion == Motion::Held {
            return self.follow_hand(goal, now);
        }
        let bodies = self.bodies(now);
        let thrown = self.hand.take().filter(|hand| hand.is_moving(now));
        let thrown = thrown.map_or([0.0; N], |hand| hand.velocity);
        self.start = array::from_fn(|i| Body {
            distance: bodies[i].distance + f64::from(self.goal[i]) - f64::from(goal[i]),
            velocity: bodies[i].velocity + thrown[i],
        });
        self.goal = goal;
        self.motion = motion;
        self.since = now;
    }

    /// The distance to the goal stays what it is, and goes on shrinking as it did.
    fn follow_hand(&mut self, goal: [f32; N], now: Time) {
        let before = self.hand.unwrap_or(Hand {
            goal: self.goal,
            at: self.since,
            velocity: [0.0; N],
        });
        self.goal = goal;
        let millis = now.since(before.at);
        // Two views drawn at the same moment tell nothing about the speed.
        self.hand = Some(if millis < 1.0 {
            before
        } else {
            let speed =
                |i: usize| (f64::from(goal[i]) - f64::from(before.goal[i])) * 1000.0 / millis;
            Hand {
                goal,
                at: now,
                velocity: array::from_fn(speed),
            }
        });
    }

    /// Whether a hand moves the goal: what it does next matters.
    pub(crate) fn is_held(&self, now: Time) -> bool {
        self.hand.is_some_and(|hand| hand.is_moving(now))
    }

    /// Displaces the values without touching the goal nor the speed.
    pub(crate) fn push(&mut self, by: [f32; N], motion: Motion, now: Time) {
        self.aim(self.goal, motion, now);
        for (body, by) in self.start.iter_mut().zip(by) {
            body.distance += f64::from(by);
        }
    }

    pub(crate) fn values(&self, now: Time) -> [f32; N] {
        let bodies = self.bodies(now);
        array::from_fn(|i| {
            if self.is_close(bodies[i]) {
                self.goal[i]
            } else {
                (f64::from(self.goal[i]) + bodies[i].distance) as f32
            }
        })
    }

    /// How fast the values change, per second. Zero once they are close enough to their goal.
    pub(crate) fn velocities(&self, now: Time) -> [f32; N] {
        self.bodies(now).map(|body| {
            if self.is_close(body) {
                0.0
            } else {
                body.velocity as f32
            }
        })
    }

    pub(crate) fn is_settled(&self, now: Time) -> bool {
        self.bodies(now).into_iter().all(|body| self.is_close(body))
    }

    fn is_close(&self, body: Body) -> bool {
        let reach = match self.motion {
            Motion::Spring(spring) => spring.reach(body),
            Motion::Instant | Motion::Tween { .. } | Motion::Held => body.distance.abs(),
        };
        reach < f64::from(self.precision)
    }

    fn bodies(&self, now: Time) -> [Body; N] {
        let millis = now.since(self.since);
        self.start.map(|body| match self.motion {
            Motion::Instant | Motion::Held => Body::default(),
            Motion::Spring(spring) => spring.after(body, millis / 1000.0),
            Motion::Tween { millis: duration } => ease_out(body, millis, f64::from(duration)),
        })
    }
}

impl<const N: usize> Hand<N> {
    fn is_moving(&self, now: Time) -> bool {
        now.since(self.at) < HAND_RESTS
    }
}

/// Fast at first, then slower and slower.
fn ease_out(start: Body, millis: f64, duration: f64) -> Body {
    let left = 1.0 - (millis / duration.max(1.0)).clamp(0.0, 1.0);
    Body {
        distance: start.distance * left.powi(3),
        velocity: -start.distance * 3.0 * left.powi(2) / (duration.max(1.0) / 1000.0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::motion::{FADE, PANELS, ROWS, SIDEBAR, TOUCH};
    use proptest::prelude::*;

    const START: Time = Time::from_millis(1000.0);

    fn from_to(from: f32, to: f32, motion: Motion) -> Track<1> {
        let mut track = Track::at_rest([from], 0.01);
        track.aim([to], motion, START);
        track
    }

    fn motions() -> impl Strategy<Value = Motion> {
        prop::sample::select(vec![
            TOUCH,
            ROWS,
            PANELS,
            SIDEBAR,
            FADE,
            Motion::spring(200.0, 60.0),
        ])
    }

    #[test]
    fn a_tween_ends_on_time() {
        let track = from_to(0.0, 1.0, FADE);
        assert!(!track.is_settled(START + 80.0));
        assert!(track.is_settled(START + 120.0));
        assert!((track.values(START + 120.0)[0] - 1.0).abs() < f32::EPSILON);
    }

    #[test]
    fn an_instant_motion_is_already_over() {
        let track = from_to(0.0, 50.0, Motion::Instant);
        assert!(track.is_settled(START));
        assert!((track.values(START)[0] - 50.0).abs() < f32::EPSILON);
    }

    #[test]
    fn the_presets_settle_in_less_than_a_second() {
        for motion in [TOUCH, ROWS, PANELS, SIDEBAR, FADE] {
            let track = from_to(0.0, 300.0, motion);
            assert!(track.is_settled(START + 900.0), "{motion:?}");
        }
    }

    proptest! {
        #[test]
        fn a_change_of_goal_never_makes_a_jump(
            first in motions(), second in motions(),
            goals in prop::array::uniform3(-500.0_f32..500.0),
            at in 0.0_f64..600.0,
        ) {
            let mut track = from_to(goals[0], goals[1], first);
            let now = START + at;
            let before = track.values(now)[0];
            track.aim([goals[2]], second, now);
            let after = track.values(now)[0];
            prop_assert!((before - after).abs() < 0.02, "{before} {after}");
        }

        #[test]
        fn everything_ends_exactly_on_its_goal(
            motion in motions(), from in -500.0_f32..500.0, to in -500.0_f32..500.0,
        ) {
            let track = from_to(from, to, motion);
            let late = START + 5000.0;
            prop_assert!(track.is_settled(late));
            prop_assert_eq!(track.values(late)[0].to_bits(), to.to_bits());
        }

        #[test]
        fn what_has_settled_does_not_move_again(
            motion in motions(), to in -500.0_f32..500.0, at in 0.0_f64..2000.0,
        ) {
            let track = from_to(0.0, to, motion);
            if track.is_settled(START + at) {
                prop_assert!(track.is_settled(START + at + 8.0));
                prop_assert!(track.is_settled(START + at + 300.0));
            }
        }
    }

    #[test]
    fn speed_is_carried_over_to_the_new_goal() {
        let mut track = from_to(0.0, 100.0, PANELS);
        let now = START + 60.0;
        track.aim([0.0], PANELS, now);
        let turning = track.values(now + 10.0)[0];
        assert!(
            turning > track.values(now)[0],
            "it goes on before it turns back"
        );
    }

    #[test]
    fn a_hand_is_followed_exactly() {
        let mut track = Track::at_rest([0.0_f32], 0.01);
        for step in 1..5_u8 {
            let now = START + f64::from(step) * 16.0;
            let goal = f32::from(step) * 10.0;
            track.aim([goal], Motion::Held, now);
            assert!((track.values(now)[0] - goal).abs() < f32::EPSILON);
        }
    }

    #[test]
    fn a_hand_that_takes_over_makes_no_jump_and_soon_holds_the_thing_itself() {
        let mut track = from_to(0.0, 100.0, SIDEBAR);
        let now = START + 100.0;
        let before = track.values(now)[0];
        track.aim([103.0], Motion::Held, now);
        assert!((track.values(now)[0] - before).abs() < 4.0);
        assert!(!track.is_settled(now));
        track.aim([110.0], Motion::Held, now + 900.0);
        assert!((track.values(now + 900.0)[0] - 110.0).abs() < 0.1);
    }

    /// Where a spring takes something that a hand moved at 1000 per second until 100, after this
    /// long.
    fn thrown_after(pause: f64) -> [f32; 2] {
        let mut track = Track::at_rest([0.0_f32], 0.01);
        for step in 1..=10_u8 {
            let now = START + f64::from(step) * 10.0;
            track.aim([f32::from(step) * 10.0], Motion::Held, now);
        }
        let released = START + 100.0 + pause;
        track.aim([200.0], SIDEBAR, released);
        [0.0, 10.0].map(|millis| track.values(released + millis)[0])
    }

    #[test]
    fn what_a_hand_throws_goes_on_at_its_speed() {
        let [before, after] = thrown_after(8.0);
        assert!((before - 100.0).abs() < 0.01);
        assert!((after - before - 10.0).abs() < 2.0, "{before} {after}");
    }

    #[test]
    fn what_a_hand_puts_down_starts_from_rest() {
        let [before, after] = thrown_after(400.0);
        assert!(after - before < 3.0, "{before} {after}");
    }

    #[test]
    fn a_push_displaces_without_changing_the_goal() {
        let mut track = Track::at_rest([0.0_f32], 0.01);
        track.push([34.0], ROWS, START);
        assert!((track.values(START)[0] - 34.0).abs() < 1e-3);
        assert!(track.values(START + 1000.0)[0].abs() < f32::EPSILON);
    }
}
