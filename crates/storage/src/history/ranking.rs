//! One number that orders pages by how often *and* how recently they were visited.
//!
//! Give each visit a weight that halves every month. The sum of the weights changes with time,
//! but not the order between pages, so instead of the sum we keep the date at which it falls
//! to 1. That date never needs refreshing: it can be stored and indexed.

use solstice_domain::time::{DAY, Timestamp};

const HALF_LIFE: f64 = (30 * DAY) as f64;

/// Room below the milliseconds, to give each page a rank of its own.
const TIE_BITS: u32 = 20;
const TIE_MASK: i64 = (1 << TIE_BITS) - 1;
const LAST_DATE: i64 = i64::MAX >> TIE_BITS;

/// The date after `times` more visits at `at`, given the date before them.
pub(super) fn date_after(previous: Option<i64>, at: Timestamp, times: u32) -> i64 {
    let gained = at.0 as f64 + HALF_LIFE * f64::from(times.max(1)).log2();
    let date = previous.map_or(gained, |previous| {
        // The logarithm of a sum of powers, written so that nothing overflows.
        let (low, high) = (gained.min(previous as f64), gained.max(previous as f64));
        high + HALF_LIFE * ((low - high) / HALF_LIFE).exp2().ln_1p() / std::f64::consts::LN_2
    });
    (date.round() as i64).clamp(0, LAST_DATE)
}

/// A rank from a date; `tie` keeps pages with the same date apart.
pub(super) const fn rank(date: i64, tie: i64) -> i64 {
    (date << TIE_BITS) | (tie & TIE_MASK)
}

pub(super) const fn date_of(rank: i64) -> i64 {
    rank >> TIE_BITS
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;
    use solstice_domain::time::HOUR;

    const NOW: i64 = 1_800_000_000_000;

    fn date_of_visits(visits: &[i64]) -> i64 {
        visits
            .iter()
            .fold(None, |date, at| Some(date_after(date, Timestamp(*at), 1)))
            .unwrap()
    }

    #[test]
    fn a_habit_outranks_a_single_recent_visit() {
        let daily: Vec<_> = (1..15).map(|day| NOW - day * DAY).collect();
        assert!(date_of_visits(&daily) > date_of_visits(&[NOW]));
    }

    #[test]
    fn an_old_habit_gives_way_to_a_recent_one() {
        let old: Vec<_> = (0..20).map(|day| NOW - 400 * DAY + day * DAY).collect();
        assert!(date_of_visits(&[NOW - HOUR, NOW]) > date_of_visits(&old));
    }

    proptest! {
        #[test]
        fn a_visit_never_lowers_a_page(first in 0..NOW, second in 0..NOW) {
            let before = date_of_visits(&[first]);
            prop_assert!(date_of_visits(&[first, second]) >= before);
        }

        #[test]
        fn the_order_of_visits_hardly_matters(mut visits in prop::collection::vec(NOW - 400 * DAY..NOW, 1..20)) {
            let given = date_of_visits(&visits);
            visits.reverse();
            // Rounded to the millisecond at each step.
            prop_assert!((given - date_of_visits(&visits)).abs() <= 20);
        }

        #[test]
        fn grouped_visits_weigh_as_much_as_single_ones(times in 1u32..200) {
            let single = date_of_visits(&vec![NOW; times as usize]);
            let grouped = date_after(None, Timestamp(NOW), times);
            prop_assert!((single - grouped).abs() <= i64::from(times));
        }

        #[test]
        fn ranks_follow_dates_whatever_the_tie(date in 0..NOW, tie: i64, other: i64) {
            prop_assert!(rank(date, tie) < rank(date + 1, other));
            prop_assert_eq!(date_of(rank(date, tie)), date);
        }

        #[test]
        fn extreme_dates_do_not_overflow(previous in 0..=LAST_DATE, at: i64, times: u32) {
            let date = date_after(Some(previous), Timestamp(at), times);
            prop_assert!(rank(date, i64::MAX) >= 0);
        }
    }
}
