//! Values that slide between two limits.

use super::Element;
use std::ops::RangeInclusive;

/// A number that the user can change by dragging or with the arrow keys; see
/// [`Element::adjustable`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Adjustable {
    pub(crate) value: f32,
    pub(crate) min: f32,
    pub(crate) max: f32,
    pub(crate) step: f32,
    pub(crate) inset: f32,
}

impl Adjustable {
    pub fn new(value: f32, limits: RangeInclusive<f32>) -> Self {
        let (min, max) = (*limits.start(), limits.end().max(*limits.start()));
        Self {
            value: value.clamp(min, max),
            min,
            max,
            step: (max - min) / 100.0,
            inset: 0.0,
        }
    }

    /// The smallest change, one hundredth of the whole by default.
    #[must_use]
    pub fn step(self, step: f32) -> Self {
        Self {
            step: step.abs().max(f32::EPSILON),
            ..self
        }
    }

    /// How far from the edges of the element the limits are: half the width of a thumb.
    #[must_use]
    pub fn inset(self, inset: f32) -> Self {
        Self { inset, ..self }
    }

    /// The value as a part of the whole, from zero to one.
    pub fn share(&self) -> f32 {
        if self.max > self.min {
            (self.value - self.min) / (self.max - self.min)
        } else {
            0.0
        }
    }

    /// The closest value allowed.
    pub(crate) fn round(&self, value: f32) -> f32 {
        let steps = ((value - self.min) / self.step).round();
        (self.min + steps * self.step).clamp(self.min, self.max)
    }

    pub(crate) fn at_share(&self, share: f32) -> f32 {
        self.round(self.min + share.clamp(0.0, 1.0) * (self.max - self.min))
    }
}

/// What to say when the value changes.
pub(crate) struct Adjust<M> {
    pub value: Adjustable,
    pub make: Box<dyn Fn(f32) -> M>,
}

impl<M> Element<M> {
    /// Makes the element a slider: pressing it or dragging along it changes the value, and so do
    /// the arrows, Page Up, Page Down, Home and End.
    pub fn adjustable(mut self, value: Adjustable, make: impl Fn(f32) -> M + 'static) -> Self {
        self.flags.focusable = true;
        self.handlers().adjust = Some(Adjust {
            value,
            make: Box::new(make),
        });
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    proptest! {
        #[test]
        fn values_stay_within_the_limits(
            value in -50.0_f32..50.0, min in -20.0_f32..0.0, max in 0.0_f32..20.0,
            step in 0.01_f32..5.0,
        ) {
            let adjustable = Adjustable::new(value, min..=max).step(step);
            let rounded = adjustable.round(value);
            prop_assert!(rounded >= min && rounded <= max);
            prop_assert!((0.0..=1.0).contains(&adjustable.share()));
        }
    }

    #[test]
    fn a_range_without_length_does_not_divide_by_zero() {
        assert!(Adjustable::new(3.0, 3.0..=3.0).share().abs() < f32::EPSILON);
    }
}
