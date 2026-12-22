//! How much a page is part of the habits of the user: frequency and recency in one number.

use crate::time::{DAY, Timestamp};

/// After this long without a visit, past visits count about half.
const HALF_LIFE_DAYS: f32 = 10.0;

/// What remains of old habits: a page visited a hundred times is never quite forgotten.
const NEVER_FORGOTTEN: f32 = 0.1;

/// The number of visits, weighted by how recent the last one is.
pub fn frecency(visit_count: u32, visited_at: Timestamp, now: Timestamp) -> f32 {
    let days = now.since(visited_at) as f32 / DAY as f32;
    let freshness = (-days / HALF_LIFE_DAYS).exp2();
    visit_count as f32 * freshness.mul_add(1.0 - NEVER_FORGOTTEN, NEVER_FORGOTTEN)
}

/// 0 for a page never visited, close to 1 for a daily one.
pub(super) fn habit(frecency: f32) -> f32 {
    frecency / (frecency + 5.0)
}

/// 1 right now, 0.5 after a day.
pub(super) fn recency(at: Timestamp, now: Timestamp) -> f32 {
    let days = now.since(at) as f32 / DAY as f32;
    1.0 / (1.0 + days)
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn a_recent_habit_beats_an_old_one() {
        let now = Timestamp(1_000 * DAY);
        let recent = frecency(5, now, now);
        let old = frecency(20, Timestamp(900 * DAY), now);
        assert!(recent > old);
        assert!(old > frecency(1, now, now));
    }

    proptest! {
        #[test]
        fn more_or_later_visits_never_count_less(
            visits in 0_u32..10_000,
            at in 0_i64..1_000,
            later in 0_i64..1_000,
        ) {
            let now = Timestamp(1_000 * DAY);
            let base = frecency(visits, Timestamp(at * DAY), now);
            prop_assert!(frecency(visits + 1, Timestamp(at * DAY), now) > base);
            prop_assert!(frecency(visits, Timestamp((at + later) * DAY), now) >= base);
            prop_assert!((0.0..1.0).contains(&habit(base)));
        }
    }
}
