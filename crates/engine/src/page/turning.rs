use solstice_domain::geometry::Point;

/// Two fingers going sideways turn back or forward, once the page can show nothing more that way.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) enum Turning {
    #[default]
    Idle,
    /// The fingers rest on the touchpad and went that far. The page may have said whether it has
    /// a use for it.
    Following {
        travelled: Point,
        free: Option<bool>,
    },
    /// The fingers left before the page said anything.
    Waiting { direction: i8 },
    /// The page was turned. The impetus that the system adds belongs to the one that left.
    Turned,
}

impl Turning {
    /// Logical pixels: more than a scroll that slips.
    const FAR: f32 = 100.0;

    /// Fingers touch the touchpad or leave it. Returns -1 to turn back, and 1 to turn forward.
    pub(crate) fn rest(&mut self, resting: bool) -> Option<i8> {
        let before = std::mem::take(self);
        if resting {
            *self = Self::Following {
                travelled: Point::default(),
                free: None,
            };
            return None;
        }
        let Self::Following { travelled, free } = before else {
            return None;
        };
        let far = travelled.x.abs() >= Self::FAR && travelled.x.abs() > 2.0 * travelled.y.abs();
        if !far || free == Some(false) {
            return None;
        }
        // Fingers that go to the right pull the previous page back.
        *self = Self::Waiting {
            direction: if travelled.x > 0.0 { -1 } else { 1 },
        };
        if free.is_some() {
            self.answer(true)
        } else {
            None
        }
    }

    /// The fingers went that far, or the system after them. Returns whether the page is to know.
    pub(crate) fn travel(&mut self, by: Point) -> bool {
        if let Self::Following { travelled, .. } = self {
            travelled.x += by.x;
            travelled.y += by.y;
        }
        *self != Self::Turned
    }

    /// What the page says of a movement: whether it had no use for it.
    pub(crate) fn answer(&mut self, useless: bool) -> Option<i8> {
        match self {
            Self::Following { free, .. } => *free = Some(useless && free.unwrap_or(true)),
            Self::Waiting { direction } => {
                let direction = *direction;
                *self = if useless { Self::Turned } else { Self::Idle };
                return useless.then_some(direction);
            }
            Self::Idle | Self::Turned => {}
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn after(movements: &[(f32, f32)], answers: &[bool]) -> Turning {
        let mut turning = Turning::default();
        assert_eq!(turning.rest(true), None);
        for (x, y) in movements {
            assert!(turning.travel(Point::new(*x, *y)));
        }
        for useless in answers {
            assert_eq!(turning.answer(*useless), None);
        }
        turning
    }

    #[test]
    fn fingers_to_the_right_turn_back_and_to_the_left_forward() {
        let far = [(60.0, 3.0), (60.0, -8.0)];
        assert_eq!(after(&far, &[true, true]).rest(false), Some(-1));
        let far = far.map(|(x, y)| (-x, y));
        assert_eq!(after(&far, &[true]).rest(false), Some(1));
    }

    #[test]
    fn a_page_that_uses_the_movement_is_not_turned() {
        let far = [(200.0, 0.0)];
        // It reached its edge on the way: the next swipe will turn it.
        for answers in [[false, false], [false, true], [true, false]] {
            assert_eq!(after(&far, &answers).rest(false), None);
        }
    }

    #[test]
    fn a_short_movement_or_a_slanted_one_turns_nothing() {
        for movement in [(80.0, 0.0), (200.0, 150.0), (0.0, 300.0)] {
            assert_eq!(after(&[movement], &[true]).rest(false), None);
        }
        // Coming back is how to change one's mind.
        let back = [(200.0, 0.0), (-150.0, 0.0)];
        assert_eq!(after(&back, &[true]).rest(false), None);
    }

    #[test]
    fn a_page_that_is_slow_to_answer_is_turned_when_it_does() {
        let mut turning = after(&[(200.0, 0.0)], &[]);
        assert_eq!(turning.rest(false), None);
        assert_eq!(turning.answer(true), Some(-1));
        assert_eq!(turning.answer(true), None, "once");
        // Unless other fingers came meanwhile.
        let mut turning = after(&[(200.0, 0.0)], &[]);
        turning.rest(false);
        turning.rest(true);
        assert_eq!(turning.answer(true), None);
    }

    #[test]
    fn the_impetus_of_a_turn_does_not_scroll_the_next_page() {
        let mut turning = after(&[(200.0, 0.0)], &[true]);
        turning.rest(false);
        assert!(!turning.travel(Point::new(30.0, 0.0)));
        turning.rest(true);
        assert!(turning.travel(Point::new(0.0, 30.0)));
    }
}
