//! Page zoom moves along fixed steps, so that zooming in then out always comes back.

pub const DEFAULT_ZOOM: f64 = 1.0;

/// Those of Chromium, to the last digit: it goes along them too when the wheel is turned with
/// Control, and would stop twice at steps that only look the same.
const STEPS: [f64; 17] = [
    0.25,
    1.0 / 3.0,
    0.5,
    2.0 / 3.0,
    0.75,
    0.8,
    0.9,
    1.0,
    1.1,
    1.25,
    1.5,
    1.75,
    2.0,
    2.5,
    3.0,
    4.0,
    5.0,
];
pub const MIN_ZOOM: f64 = STEPS[0];
pub const MAX_ZOOM: f64 = STEPS[STEPS.len() - 1];

/// Chromium stores zoom as a logarithm: a factor comes back slightly off the step it was set to.
const TOLERANCE: f64 = 0.004;

/// The next larger step.
pub fn zoom_in(factor: f64) -> f64 {
    let factor = clamp_zoom(factor);
    STEPS
        .into_iter()
        .find(|step| *step > factor + TOLERANCE)
        .unwrap_or(MAX_ZOOM)
}

/// The next smaller step.
pub fn zoom_out(factor: f64) -> f64 {
    let factor = clamp_zoom(factor);
    STEPS
        .into_iter()
        .rev()
        .find(|step| *step < factor - TOLERANCE)
        .unwrap_or(MIN_ZOOM)
}

/// Brings any number, however it was obtained, into the supported range.
pub fn clamp_zoom(factor: f64) -> f64 {
    if factor.is_finite() {
        factor.clamp(MIN_ZOOM, MAX_ZOOM)
    } else {
        DEFAULT_ZOOM
    }
}

pub fn zoom_percent(factor: f64) -> u32 {
    (clamp_zoom(factor) * 100.0).round() as u32
}

/// The inverse of [`zoom_percent`], which gives the steps back exactly.
pub(super) fn zoom_factor(percent: u32) -> f64 {
    STEPS
        .into_iter()
        .find(|step| zoom_percent(*step) == percent)
        .unwrap_or_else(|| clamp_zoom(f64::from(percent) / 100.0))
}

/// Whether the zoom is worth showing to the user.
pub fn is_zoomed(factor: f64) -> bool {
    (clamp_zoom(factor) - DEFAULT_ZOOM).abs() > TOLERANCE
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn zooming_in_from_the_default_goes_to_the_next_step() {
        assert_eq!(zoom_percent(zoom_in(DEFAULT_ZOOM)), 110);
    }

    #[test]
    fn zooming_out_from_the_default_goes_to_the_previous_step() {
        assert_eq!(zoom_percent(zoom_out(DEFAULT_ZOOM)), 90);
    }

    #[test]
    fn zoom_stops_at_both_ends() {
        assert_eq!(zoom_percent(zoom_in(5.0)), 500);
        assert_eq!(zoom_percent(zoom_out(0.25)), 25);
    }

    #[test]
    fn a_factor_between_two_steps_joins_the_neighbouring_step() {
        assert_eq!(zoom_percent(zoom_in(1.3)), 150);
        assert_eq!(zoom_percent(zoom_out(1.3)), 125);
    }

    #[test]
    fn a_rounding_error_does_not_swallow_a_key_press() {
        assert_eq!(zoom_percent(zoom_in(1.099_999)), 125);
        assert_eq!(zoom_percent(zoom_out(1.100_001)), 100);
    }

    #[test]
    fn a_number_that_makes_no_sense_means_the_default_zoom() {
        assert_eq!(zoom_percent(f64::NAN), 100);
        assert_eq!(zoom_percent(f64::INFINITY), 100);
    }

    #[test]
    fn only_a_noticeable_change_counts_as_zoomed() {
        assert!(!is_zoomed(1.000_1));
        assert!(is_zoomed(1.1));
    }

    proptest! {
        #[test]
        fn zoom_always_stays_in_range(factor in any::<f64>()) {
            for result in [zoom_in(factor), zoom_out(factor), clamp_zoom(factor)] {
                prop_assert!((MIN_ZOOM..=MAX_ZOOM).contains(&result));
            }
        }

        #[test]
        fn a_step_is_found_back_from_what_the_user_reads(index in 0..STEPS.len()) {
            let step = STEPS[index];
            prop_assert_eq!(zoom_factor(zoom_percent(step)).to_bits(), step.to_bits());
        }

        #[test]
        fn zooming_in_then_out_comes_back_to_the_step(index in 0..STEPS.len() - 1) {
            let step = STEPS[index];
            prop_assert_eq!(zoom_percent(zoom_out(zoom_in(step))), zoom_percent(step));
        }
    }
}
