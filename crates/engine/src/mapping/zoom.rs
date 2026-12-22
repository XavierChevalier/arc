//! Chromium counts zoom in levels, each 1.2 times the previous one; level 0 is 100 %.

const STEP: f64 = 1.2;
const SMALLEST: f64 = 0.25;
const LARGEST: f64 = 5.0;

/// Level that shows a page `factor` times its natural size, within what Chromium supports.
pub(crate) fn level(factor: f64) -> f64 {
    if factor.is_finite() {
        factor.clamp(SMALLEST, LARGEST).ln() / STEP.ln()
    } else {
        0.0
    }
}

/// The inverse of [`level`].
pub(crate) fn factor(level: f64) -> f64 {
    STEP.powf(level)
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn a_factor_of_one_is_level_zero() {
        assert!(level(1.0).abs() < 1e-12);
    }

    #[test]
    fn a_meaningless_factor_leaves_the_page_at_its_natural_size() {
        for factor in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert!(level(factor).abs() < 1e-12);
        }
    }

    proptest! {
        #[test]
        fn a_level_brings_back_the_factor_it_came_from(factor in SMALLEST..LARGEST) {
            prop_assert!((super::factor(level(factor)) - factor).abs() < 1e-9);
        }

        #[test]
        fn a_level_never_leaves_the_supported_range(factor in proptest::num::f64::ANY) {
            let shown = super::factor(level(factor));
            prop_assert!((SMALLEST - 1e-9..=LARGEST + 1e-9).contains(&shown));
        }
    }
}
