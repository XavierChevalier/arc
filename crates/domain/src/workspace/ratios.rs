//! Shares of a split. Every function returns sizes that are valid together: each pane is at least
//! [`MIN_PANE_RATIO`] wide and they add up to 1.

use super::MIN_PANE_RATIO;

/// Rounding errors stay well below this, a visible gap well above.
const TOLERANCE: f32 = 1e-3;

pub(super) fn are_valid(ratios: &[f32]) -> bool {
    let total: f32 = ratios.iter().sum();
    ratios
        .iter()
        .all(|ratio| *ratio >= MIN_PANE_RATIO - TOLERANCE)
        && (total - 1.0).abs() <= TOLERANCE
}

pub(super) fn equal(panes: usize) -> Vec<f32> {
    vec![1.0 / panes as f32; panes]
}

/// Turns any weights into valid shares, keeping their proportions as far as the minimum allows.
pub(super) fn fitted(weights: &[f32]) -> Vec<f32> {
    let weight = |raw: f32| if raw.is_finite() { raw.max(0.0) } else { 0.0 };
    let total: f32 = weights.iter().copied().map(weight).sum();
    let surplus: Vec<f32> = weights
        .iter()
        .map(|raw| (weight(*raw) / total - MIN_PANE_RATIO).max(0.0))
        .collect();
    let shared: f32 = surplus.iter().sum();
    // Also catches a total of zero, or one too large to be represented.
    if !shared.is_normal() {
        return equal(weights.len());
    }
    let to_share = 1.0 - MIN_PANE_RATIO * weights.len() as f32;
    surplus
        .iter()
        .map(|extra| MIN_PANE_RATIO + to_share * extra / shared)
        .collect()
}

/// Makes room for a pane that gets a fair share, the others shrinking in proportion.
pub(super) fn with_inserted(ratios: &[f32], index: usize) -> Vec<f32> {
    let mut weights = ratios.to_vec();
    weights.insert(index.min(ratios.len()), 1.0 / ratios.len() as f32);
    fitted(&weights)
}

/// Gives the share of a pane back to the others, in proportion.
pub(super) fn without(ratios: &[f32], index: usize) -> Vec<f32> {
    let mut weights = ratios.to_vec();
    if index < weights.len() {
        weights.remove(index);
    }
    fitted(&weights)
}

/// Moves the divider that follows pane `divider` to `position` along the axis (0 to 1). Only the
/// two panes it separates change. `None` if there is no such divider or position.
pub(super) fn with_divider(ratios: &[f32], divider: usize, position: f32) -> Option<Vec<f32>> {
    let pair = ratios.get(divider)? + ratios.get(divider + 1)?;
    if !position.is_finite() {
        return None;
    }
    let before: f32 = ratios[..divider].iter().sum();
    let first = (position - before)
        .min(pair - MIN_PANE_RATIO)
        .max(MIN_PANE_RATIO);
    let mut resized = ratios.to_vec();
    resized[divider] = first;
    resized[divider + 1] = pair - first;
    Some(fitted(&resized))
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn close(left: &[f32], right: &[f32]) -> bool {
        left.len() == right.len()
            && left
                .iter()
                .zip(right)
                .all(|(a, b)| (a - b).abs() < TOLERANCE)
    }

    #[test]
    fn valid_sizes_are_left_as_they_are() {
        assert!(close(&fitted(&[0.2, 0.5, 0.3]), &[0.2, 0.5, 0.3]));
    }

    #[test]
    fn a_pane_that_is_too_thin_gets_the_minimum() {
        assert!(close(&fitted(&[0.05, 0.95]), &[0.15, 0.85]));
    }

    #[test]
    fn a_new_pane_gets_a_fair_share() {
        assert!(close(&with_inserted(&[0.5, 0.5], 1), &[1.0 / 3.0; 3]));
    }

    #[test]
    fn a_removed_pane_leaves_its_room_to_the_others_in_proportion() {
        assert!(close(&without(&[0.5, 0.2, 0.3], 0), &[0.4, 0.6]));
    }

    #[test]
    fn a_divider_only_changes_the_panes_it_separates() {
        let resized = with_divider(&[0.25, 0.25, 0.5], 0, 0.3).unwrap();
        assert!(close(&resized, &[0.3, 0.2, 0.5]));
    }

    #[test]
    fn a_divider_stops_before_a_pane_gets_too_thin() {
        let resized = with_divider(&[0.4, 0.6], 0, 0.99).unwrap();
        assert!(close(&resized, &[0.85, 0.15]));
    }

    #[test]
    fn a_divider_that_does_not_exist_cannot_move() {
        assert_eq!(with_divider(&[0.5, 0.5], 1, 0.5), None);
        assert_eq!(with_divider(&[0.5, 0.5], 0, f32::NAN), None);
    }

    proptest! {
        #[test]
        fn any_weights_give_valid_sizes(weights in prop::collection::vec(any::<f32>(), 2..=4)) {
            let ratios = fitted(&weights);
            prop_assert_eq!(ratios.len(), weights.len());
            prop_assert!(are_valid(&ratios), "{:?}", ratios);
        }
    }
}
