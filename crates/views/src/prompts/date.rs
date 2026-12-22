//! The day of a date, in the calendar everybody uses.

const SECONDS_IN_A_DAY: i64 = 86_400;

/// The year, the month and the day, months and days counting from 1.
pub(super) fn civil(seconds: i64, utc_offset_minutes: i32) -> (i64, u8, u8) {
    let local = seconds.saturating_add(i64::from(utc_offset_minutes) * 60);
    // Years begin in March here, so that the odd day of leap years comes last, and are grouped by
    // four centuries, which all have the same number of days.
    let days = local.div_euclid(SECONDS_IN_A_DAY) + 719_468;
    let era = days.div_euclid(146_097);
    let day_of_era = days.rem_euclid(146_097);
    let leap_days = day_of_era / 1_460 - day_of_era / 36_524 + day_of_era / 146_096;
    let year_of_era = (day_of_era - leap_days) / 365;
    let first = 365 * year_of_era + year_of_era / 4 - year_of_era / 100;
    let day_of_year = day_of_era - first;
    let month_from_march = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_from_march + 2) / 5 + 1;
    let month = (month_from_march + 2) % 12 + 1;
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    let small = |number: i64| u8::try_from(number).unwrap_or_default();
    (year, small(month), small(day))
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn known_moments_fall_on_their_day() {
        assert_eq!(civil(0, 0), (1970, 1, 1));
        assert_eq!(civil(-1, 0), (1969, 12, 31));
        assert_eq!(civil(951_782_400, 0), (2000, 2, 29));
        assert_eq!(civil(1_760_000_000, 0), (2025, 10, 9));
        assert_eq!(civil(4_107_542_400, 0), (2100, 3, 1));
    }

    #[test]
    fn the_day_is_that_of_the_place() {
        // 22:53 in Greenwich.
        let evening = 1_760_000_000 + 14 * 3_600;
        assert_eq!(civil(evening, 0), (2025, 10, 9));
        assert_eq!(civil(evening, 120), (2025, 10, 10));
    }

    proptest! {
        #[test]
        fn days_follow_one_another(day in -200_000_i64..200_000) {
            let (today, tomorrow) = (civil(day * 86_400, 0), civil((day + 1) * 86_400, 0));
            prop_assert!(today < tomorrow);
            let next_day = today.2 + 1 == tomorrow.2 && today.1 == tomorrow.1;
            prop_assert!(next_day || (tomorrow.2 == 1 && today.2 >= 28));
        }
    }
}
