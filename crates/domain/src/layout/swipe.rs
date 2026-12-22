//! Sliding from one space to the next with two fingers.

/// A swipe in progress. Distances are positive towards the next space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpaceSwipe {
    /// The distance that goes from one space to the next, usually the width of the sidebar.
    pub width: f32,
    /// The space shown when the swipe began.
    pub current: usize,
    pub count: usize,
}

/// How far the strip can be pulled past its ends, in spaces.
const STRETCH: f32 = 0.28;
/// Pixels per second from which a swipe is a flick: it goes on in its direction, however short.
const FLICK: f32 = 420.0;

impl SpaceSwipe {
    /// What to show, in spaces: 1.5 is half-way between the second and the third. Past the ends
    /// the strip resists more and more, as if held by a rubber band.
    pub fn position(&self, travelled: f32) -> f32 {
        let position = self.unbound(travelled);
        let last = self.last();
        if position < 0.0 {
            -stretched(-position)
        } else if position > last {
            last + stretched(position - last)
        } else {
            position
        }
    }

    /// The space to come to rest on once the fingers are lifted, `velocity` being in pixels per
    /// second.
    pub fn settle(&self, travelled: f32, velocity: f32) -> usize {
        let position = self.unbound(travelled).clamp(0.0, self.last());
        let space = if velocity >= FLICK {
            position.ceil()
        } else if velocity <= -FLICK {
            position.floor()
        } else {
            position.round()
        };
        space as usize
    }

    fn unbound(&self, travelled: f32) -> f32 {
        let travelled = if travelled.is_finite() {
            travelled
        } else {
            0.0
        };
        let current = self.current.min(self.count.saturating_sub(1));
        current as f32 + travelled / self.width.max(1.0)
    }

    fn last(&self) -> f32 {
        self.count.saturating_sub(1) as f32
    }
}

/// Follows the fingers at first, then approaches [`STRETCH`] without reaching it.
fn stretched(distance: f32) -> f32 {
    STRETCH * distance / (distance + STRETCH)
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    const SWIPE: SpaceSwipe = SpaceSwipe {
        width: 200.0,
        current: 1,
        count: 3,
    };

    #[test]
    fn a_slow_swipe_goes_to_the_nearest_space() {
        assert_eq!(SWIPE.settle(80.0, 0.0), 1);
        assert_eq!(SWIPE.settle(120.0, 0.0), 2);
        assert_eq!(SWIPE.settle(-120.0, 0.0), 0);
    }

    #[test]
    fn a_flick_goes_on_even_when_it_is_short() {
        assert_eq!(SWIPE.settle(20.0, 900.0), 2);
        assert_eq!(SWIPE.settle(-20.0, -900.0), 0);
    }

    #[test]
    fn a_flick_back_cancels_the_swipe() {
        assert_eq!(SWIPE.settle(150.0, -900.0), 1);
    }

    #[test]
    fn a_flick_past_the_last_space_stays_on_it() {
        let last = SpaceSwipe {
            current: 2,
            ..SWIPE
        };
        assert_eq!(last.settle(300.0, 5_000.0), 2);
    }

    #[test]
    fn without_any_space_there_is_nowhere_to_go() {
        let none = SpaceSwipe { count: 0, ..SWIPE };
        assert_eq!(none.settle(500.0, 5_000.0), 0);
    }

    fn any_swipe() -> impl Strategy<Value = SpaceSwipe> {
        (1.0_f32..600.0, 1_usize..12, 0_usize..12).prop_map(|(width, count, current)| SpaceSwipe {
            width,
            current: current % count,
            count,
        })
    }

    proptest! {
        #[test]
        fn a_swipe_always_settles_on_an_existing_space(
            swipe in any_swipe(),
            travelled in any::<f32>(),
            velocity in any::<f32>(),
        ) {
            prop_assert!(swipe.settle(travelled, velocity) < swipe.count);
        }

        #[test]
        fn pulling_further_never_moves_back_nor_leaves_the_rubber_band(
            swipe in any_swipe(),
            travelled in -5_000.0_f32..5_000.0,
            more in 0.0_f32..500.0,
        ) {
            let (before, after) = (swipe.position(travelled), swipe.position(travelled + more));
            prop_assert!(after >= before - 1e-4);
            let last = (swipe.count - 1) as f32;
            prop_assert!((-STRETCH..=last + STRETCH).contains(&before));
        }

        #[test]
        fn the_strip_follows_the_fingers_between_spaces(
            swipe in any_swipe(),
            share in 0.0_f32..1.0,
        ) {
            // Any point of the strip, as seen from where the swipe began.
            let target = share * (swipe.count - 1) as f32;
            let travelled = (target - swipe.current as f32) * swipe.width;
            prop_assert!((swipe.position(travelled) - target).abs() < 1e-3);
        }
    }
}
