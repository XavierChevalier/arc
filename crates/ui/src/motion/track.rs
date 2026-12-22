use super::Motion;
use super::spring::Body;
use crate::time::Time;
use std::array;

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
    /// Closer than this to the goal, nobody sees the difference.
    precision: f32,
}

impl<const N: usize> Track<N> {
    pub(crate) fn at_rest(values: [f32; N], precision: f32) -> Self {
        Self {
            start: [Body::default(); N],
            goal: values,
            since: Time::ZERO,
            motion: Motion::Instant,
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
        let bodies = self.bodies(now);
        self.start = array::from_fn(|i| Body {
            distance: bodies[i].distance + f64::from(self.goal[i]) - f64::from(goal[i]),
            velocity: bodies[i].velocity,
        });
        self.goal = goal;
        self.motion = motion;
        self.since = now;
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
            Motion::Instant | Motion::Tween { .. } => body.distance.abs(),
        };
        reach < f64::from(self.precision)
    }

    fn bodies(&self, now: Time) -> [Body; N] {
        let millis = now.since(self.since);
        self.start.map(|body| match self.motion {
            Motion::Instant => Body::default(),
            Motion::Spring(spring) => spring.after(body, millis / 1000.0),
            Motion::Tween { millis: duration } => ease_out(body, millis, f64::from(duration)),
        })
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
    fn a_push_displaces_without_changing_the_goal() {
        let mut track = Track::at_rest([0.0_f32], 0.01);
        track.push([34.0], ROWS, START);
        assert!((track.values(START)[0] - 34.0).abs() < 1e-3);
        assert!(track.values(START + 1000.0)[0].abs() < f32::EPSILON);
    }
}
