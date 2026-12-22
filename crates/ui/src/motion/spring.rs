/// A spring pulling a mass of one towards its goal.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spring {
    stiffness: f32,
    damping: f32,
}

/// Where the mass is, relative to the goal, and how fast it goes, per second.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Body {
    pub distance: f64,
    pub velocity: f64,
}

impl Spring {
    /// Both values are kept above zero, so that every spring comes to rest.
    pub const fn new(stiffness: f32, damping: f32) -> Self {
        Self {
            stiffness: stiffness.max(1.0),
            damping: damping.max(1.0),
        }
    }

    /// The exact solution of `x'' = -stiffness * x - damping * x'` after some time.
    pub(super) fn after(self, start: Body, seconds: f64) -> Body {
        let (stiffness, half) = (f64::from(self.stiffness), f64::from(self.damping) / 2.0);
        let (even, odd) = decay(stiffness, half, seconds);
        let Body { distance, velocity } = start;
        Body {
            distance: distance * even + (velocity + half * distance) * odd,
            velocity: velocity * even - (stiffness * distance + half * velocity) * odd,
        }
    }

    /// The farthest the mass can still go: its energy, as a distance. It never grows, so a spring
    /// at rest stays at rest.
    pub(super) fn reach(self, body: Body) -> f64 {
        body.distance
            .hypot(body.velocity / f64::from(self.stiffness).sqrt())
    }
}

/// The two elementary movements, `e^(-half t) cos(w t)` and `e^(-half t) sin(w t) / w`, and what
/// they become when the damping is critical or stronger.
fn decay(stiffness: f64, half: f64, t: f64) -> (f64, f64) {
    let spread = half * half - stiffness;
    if spread.abs() < stiffness * 1e-9 {
        let fading = (-half * t).exp();
        return (fading, fading * t);
    }
    let rate = spread.abs().sqrt();
    if spread < 0.0 {
        let fading = (-half * t).exp();
        let (sin, cos) = (rate * t).sin_cos();
        (fading * cos, fading * sin / rate)
    } else {
        let (slow, fast) = (((rate - half) * t).exp(), ((-rate - half) * t).exp());
        (f64::midpoint(slow, fast), (slow - fast) / (2.0 * rate))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    /// Under, critically and over-damped.
    fn springs() -> impl Strategy<Value = Spring> {
        prop_oneof![
            (50.0_f32..1000.0, 0.1_f32..3.0)
                .prop_map(|(k, ratio)| Spring::new(k, 2.0 * k.sqrt() * ratio)),
            (50.0_f32..1000.0).prop_map(|k| Spring::new(k, 2.0 * k.sqrt())),
        ]
    }

    fn bodies() -> impl Strategy<Value = Body> {
        (-300.0_f64..300.0, -5000.0_f64..5000.0)
            .prop_map(|(distance, velocity)| Body { distance, velocity })
    }

    proptest! {
        #[test]
        fn the_number_of_frames_does_not_change_the_movement(
            spring in springs(), start in bodies(), frames in 1_u32..200, total in 0.0_f64..1.0,
        ) {
            let once = spring.after(start, total);
            let mut body = start;
            for _ in 0..frames {
                body = spring.after(body, total / f64::from(frames));
            }
            prop_assert!((once.distance - body.distance).abs() < 1e-4, "{once:?} {body:?}");
            prop_assert!((once.velocity - body.velocity).abs() < 1e-2, "{once:?} {body:?}");
        }

        #[test]
        fn the_movement_obeys_the_law_of_springs(
            spring in springs(), start in bodies(), at in 0.0_f64..0.5,
        ) {
            const STEP: f64 = 1e-5;
            let (before, after) = (spring.after(start, at), spring.after(start, at + STEP));
            let speed = (after.distance - before.distance) / STEP;
            let pull = (after.velocity - before.velocity) / STEP;
            let (k, c) = (f64::from(spring.stiffness), f64::from(spring.damping));
            let expected = -k * before.distance - c * before.velocity;
            let scale = k * 300.0 + c * 5000.0;
            prop_assert!((speed - before.velocity).abs() < scale * 1e-4);
            prop_assert!((pull - expected).abs() < scale * 1e-2);
        }

        #[test]
        fn energy_only_goes_down(
            spring in springs(), start in bodies(), at in 0.0_f64..2.0, later in 0.0_f64..2.0,
        ) {
            let (first, second) = (spring.after(start, at), spring.after(start, at + later));
            prop_assert!(spring.reach(second) <= spring.reach(first) + 1e-9);
        }
    }

    #[test]
    fn a_soft_damping_overshoots_and_a_strong_one_does_not() {
        let start = Body {
            distance: -100.0,
            velocity: 0.0,
        };
        let overshoot = |spring: Spring| {
            let steps = (0..200).map(|step| spring.after(start, f64::from(step) / 100.0).distance);
            steps.fold(f64::MIN, f64::max)
        };
        assert!(overshoot(Spring::new(320.0, 10.0)) > 5.0);
        assert!(overshoot(Spring::new(320.0, 80.0)) <= 0.0);
    }

    #[test]
    fn a_spring_without_friction_is_not_accepted() {
        let start = Body {
            distance: 1.0,
            velocity: 0.0,
        };
        let spring = Spring::new(100.0, 0.0);
        assert!(spring.reach(spring.after(start, 60.0)) < 1e-6);
    }
}
