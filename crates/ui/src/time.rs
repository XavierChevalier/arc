use std::ops::Add;

/// A moment on the clock of the shell, in milliseconds.
///
/// The toolkit never reads a clock: every moment is handed in, so tests move time by hand.
#[derive(Clone, Copy, Debug, Default, PartialEq, PartialOrd)]
pub struct Time(f64);

impl Time {
    pub const ZERO: Self = Self(0.0);

    pub const fn from_millis(millis: f64) -> Self {
        Self(millis)
    }

    pub const fn as_millis(self) -> f64 {
        self.0
    }

    /// Milliseconds elapsed since `earlier`, never negative.
    pub fn since(self, earlier: Self) -> f64 {
        (self.0 - earlier.0).max(0.0)
    }
}

/// Adds milliseconds.
impl Add<f64> for Time {
    type Output = Self;

    fn add(self, millis: f64) -> Self {
        Self(self.0 + millis)
    }
}

/// When the shell should draw again.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Wake {
    /// Not before something happens.
    #[default]
    Idle,
    /// At this moment, unless something happens before.
    At(Time),
    /// As soon as possible.
    Now,
}

impl Wake {
    /// The earliest of two requests.
    #[must_use]
    pub fn or_sooner(self, other: Self) -> Self {
        match (self, other) {
            (Self::Now, _) | (_, Self::Now) => Self::Now,
            (Self::At(a), Self::At(b)) => Self::At(if a <= b { a } else { b }),
            (Self::Idle, wake) | (wake, Self::Idle) => wake,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn elapsed_time_is_never_negative() {
        let (early, late) = (Time::from_millis(10.0), Time::from_millis(25.0));
        assert!((late.since(early) - 15.0).abs() < f64::EPSILON);
        assert!(early.since(late).abs() < f64::EPSILON);
    }

    #[test]
    fn the_sooner_of_two_wake_ups_wins() {
        let (soon, late) = (
            Wake::At(Time::from_millis(1.0)),
            Wake::At(Time::from_millis(2.0)),
        );
        assert_eq!(soon.or_sooner(late), soon);
        assert_eq!(late.or_sooner(soon), soon);
        assert_eq!(Wake::Idle.or_sooner(late), late);
        assert_eq!(late.or_sooner(Wake::Now), Wake::Now);
    }
}
