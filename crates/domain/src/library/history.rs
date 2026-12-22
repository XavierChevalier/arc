//! What is kept of the user's visits, and how it is presented.

use super::{HistoryEntry, TimeRange};
use crate::time::{DAY, HOUR, MINUTE, Timestamp};
use std::ops::Range;
use url::Url;

/// A page the user reached, before deciding whether to remember it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Arrival<'a> {
    pub url: &'a str,
    /// An error page was shown instead of the content.
    pub failed: bool,
    /// The page sent the user elsewhere at once: only the destination counts.
    pub redirected: bool,
}

/// The address to write in the history, or `None` when the visit leaves no trace.
pub fn recordable_url(arrival: Arrival<'_>) -> Option<String> {
    if arrival.failed || arrival.redirected {
        return None;
    }
    let mut url = Url::parse(arrival.url).ok()?;
    if !matches!(url.scheme(), "http" | "https" | "file") {
        return None;
    }
    if url.scheme() != "file" {
        // A password typed in an address must not be kept in clear in the history.
        url.set_username("").ok()?;
        url.set_password(None).ok()?;
    }
    Some(url.into())
}

impl TimeRange {
    /// From the first moment included to the first one excluded. Open towards the future: when
    /// the clock was set back, the latest visits bear a date yet to come and must go too.
    pub fn bounds(self, now: Timestamp) -> Range<Timestamp> {
        let length = match self {
            Self::LastHour => HOUR,
            Self::LastDay => DAY,
            Self::LastWeek => 7 * DAY,
            Self::LastMonth => 30 * DAY,
            Self::All => return Timestamp(i64::MIN)..Timestamp(i64::MAX),
        };
        now.plus(-length)..Timestamp(i64::MAX)
    }
}

/// A date of the Gregorian calendar.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CivilDate {
    pub year: i32,
    /// 1 to 12.
    pub month: u8,
    /// 1 to 31.
    pub day: u8,
}

/// Monday first, as in ISO 8601.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Weekday {
    Monday,
    Tuesday,
    Wednesday,
    Thursday,
    Friday,
    Saturday,
    Sunday,
}

/// The heading of a day in the history.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum DayLabel {
    Today,
    Yesterday,
    Date(CivilDate, Weekday),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DayGroup<'a> {
    pub label: DayLabel,
    /// Latest visit first.
    pub entries: Vec<&'a HistoryEntry>,
}

/// Cuts a history into days as the user lives them, latest first. `utc_offset_minutes` is what
/// the local clock adds to UTC: 120 for Paris in summer.
pub fn group_by_day(
    entries: &[HistoryEntry],
    now: Timestamp,
    utc_offset_minutes: i32,
) -> Vec<DayGroup<'_>> {
    let today = local_day(now, utc_offset_minutes);
    let mut sorted: Vec<&HistoryEntry> = entries.iter().collect();
    sorted.sort_by_key(|entry| std::cmp::Reverse((entry.visited_at, entry.id)));
    sorted
        .chunk_by(|a, b| {
            local_day(a.visited_at, utc_offset_minutes)
                == local_day(b.visited_at, utc_offset_minutes)
        })
        .filter_map(|day| {
            let first = day.first()?;
            Some(DayGroup {
                label: label(local_day(first.visited_at, utc_offset_minutes), today),
                entries: day.to_vec(),
            })
        })
        .collect()
}

/// The day an instant belongs to, for anything else than a history.
pub fn day_of(at: Timestamp, now: Timestamp, utc_offset_minutes: i32) -> DayLabel {
    label(
        local_day(at, utc_offset_minutes),
        local_day(now, utc_offset_minutes),
    )
}

fn label(day: i64, today: i64) -> DayLabel {
    match today - day {
        0 => DayLabel::Today,
        1 => DayLabel::Yesterday,
        _ => DayLabel::Date(CivilDate::from_epoch_day(day), weekday(day)),
    }
}

/// Days since the first of January 1970, for a clock on the wall.
fn local_day(at: Timestamp, utc_offset_minutes: i32) -> i64 {
    at.plus(i64::from(utc_offset_minutes) * MINUTE)
        .0
        .div_euclid(DAY)
}

fn weekday(day: i64) -> Weekday {
    // The first of January 1970 was a Thursday.
    match day.rem_euclid(7) {
        0 => Weekday::Thursday,
        1 => Weekday::Friday,
        2 => Weekday::Saturday,
        3 => Weekday::Sunday,
        4 => Weekday::Monday,
        5 => Weekday::Tuesday,
        _ => Weekday::Wednesday,
    }
}

impl CivilDate {
    /// The local date of an instant.
    pub fn at(instant: Timestamp, utc_offset_minutes: i32) -> Self {
        Self::from_epoch_day(local_day(instant, utc_offset_minutes))
    }

    fn from_epoch_day(day: i64) -> Self {
        const DAYS_BEFORE_1970: i64 = 719_468;
        const DAYS_IN_400_YEARS: i64 = 146_097;
        // Counting years from the first of March puts the leap day at the very end, where it
        // disturbs nothing: every month then starts at a fixed day.
        let shifted = day + DAYS_BEFORE_1970;
        let cycle = shifted.div_euclid(DAYS_IN_400_YEARS);
        let day_of_cycle = shifted.rem_euclid(DAYS_IN_400_YEARS);
        let year_of_cycle = (day_of_cycle - day_of_cycle / 1_460 + day_of_cycle / 36_524
            - day_of_cycle / 146_096)
            / 365;
        let day_of_year =
            day_of_cycle - (365 * year_of_cycle + year_of_cycle / 4 - year_of_cycle / 100);
        // From March to January, months repeat a pattern of 153 days every five months.
        let months_since_march = (5 * day_of_year + 2) / 153;
        let day = day_of_year - (153 * months_since_march + 2) / 5 + 1;
        let month = (months_since_march + 2) % 12 + 1;
        let year = cycle * 400 + year_of_cycle + i64::from(month <= 2);
        Self {
            year: year as i32,
            month: month as u8,
            day: day as u8,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::ProfileId;
    use proptest::prelude::*;

    /// Friday 26 December 2025, noon, UTC.
    const NOW: Timestamp = Timestamp(1_766_750_400_000);

    fn visit(id: i64, at: Timestamp) -> HistoryEntry {
        HistoryEntry {
            id,
            url: format!("https://example.com/{id}"),
            title: String::new(),
            favicon: None,
            profile: ProfileId(1),
            visited_at: at,
            visit_count: 1,
        }
    }

    fn date(year: i32, month: u8, day: u8) -> CivilDate {
        CivilDate { year, month, day }
    }

    fn arrival(url: &str) -> Arrival<'_> {
        Arrival {
            url,
            failed: false,
            redirected: false,
        }
    }

    #[test]
    fn known_days_have_the_right_date() {
        for (day, expected) in [
            (0, date(1970, 1, 1)),
            (-1, date(1969, 12, 31)),
            (11_016, date(2000, 2, 29)),
            (11_017, date(2000, 3, 1)),
            (20_448, date(2025, 12, 26)),
        ] {
            assert_eq!(CivilDate::at(Timestamp(day * DAY), 0), expected);
        }
    }

    #[test]
    fn visits_are_grouped_under_today_yesterday_then_dates() {
        let entries = [
            visit(1, NOW.plus(-3 * DAY)),
            visit(2, NOW),
            visit(3, NOW.plus(-DAY)),
            visit(4, NOW.plus(-HOUR)),
        ];
        let groups: Vec<_> = group_by_day(&entries, NOW, 0)
            .into_iter()
            .map(|day| (day.label, day.entries.iter().map(|e| e.id).collect()))
            .collect();
        let tuesday = DayLabel::Date(date(2025, 12, 23), Weekday::Tuesday);
        let expected: [(DayLabel, Vec<i64>); 3] = [
            (DayLabel::Today, vec![2, 4]),
            (DayLabel::Yesterday, vec![3]),
            (tuesday, vec![1]),
        ];
        assert_eq!(groups, expected);
    }

    #[test]
    fn midnight_is_the_one_of_the_users_clock() {
        // 23:30 UTC is already the next day in Paris, and still the afternoon in New York.
        let late = Timestamp(20_447 * DAY + 23 * HOUR + 30 * MINUTE);
        let entries = [visit(1, late)];
        let label = |offset| group_by_day(&entries, NOW, offset)[0].label;
        assert_eq!(label(60), DayLabel::Today);
        assert_eq!(label(0), DayLabel::Yesterday);
        assert_eq!(label(-300), DayLabel::Yesterday);
    }

    #[test]
    fn an_empty_history_has_no_day() {
        assert!(group_by_day(&[], NOW, 0).is_empty());
    }

    #[test]
    fn a_range_covers_the_time_it_names() {
        for (range, length) in [
            (TimeRange::LastHour, HOUR),
            (TimeRange::LastDay, DAY),
            (TimeRange::LastWeek, 7 * DAY),
            (TimeRange::LastMonth, 30 * DAY),
        ] {
            let bounds = range.bounds(NOW);
            assert!(bounds.contains(&NOW) && bounds.contains(&NOW.plus(-length)));
            assert!(!bounds.contains(&NOW.plus(-length - 1)), "{range:?}");
        }
        assert!(TimeRange::All.bounds(NOW).contains(&Timestamp(0)));
    }

    #[test]
    fn visits_dated_from_the_future_are_cleared_too() {
        let tomorrow = NOW.plus(DAY);
        assert!(TimeRange::LastHour.bounds(NOW).contains(&tomorrow));
    }

    #[test]
    fn an_ordinary_visit_is_recorded() {
        for url in [
            "https://example.com/a?b#c",
            "http://example.com/",
            "file:///a.pdf",
        ] {
            assert_eq!(recordable_url(arrival(url)).as_deref(), Some(url));
        }
    }

    #[test]
    fn pages_that_mean_nothing_later_leave_no_trace() {
        for url in [
            "",
            "about:blank",
            "solstice://settings",
            "chrome://version",
            "data:text/html,hi",
            "blob:https://example.com/1234",
            "view-source:https://example.com/",
            "javascript:alert(1)",
        ] {
            assert_eq!(recordable_url(arrival(url)), None, "{url}");
        }
    }

    #[test]
    fn errors_and_redirects_leave_no_trace() {
        let ordinary = arrival("https://example.com/");
        for arrival in [
            Arrival {
                failed: true,
                ..ordinary
            },
            Arrival {
                redirected: true,
                ..ordinary
            },
        ] {
            assert_eq!(recordable_url(arrival), None);
        }
    }

    #[test]
    fn a_password_in_an_address_is_not_recorded() {
        let url = recordable_url(arrival("https://ada:hunter2@example.com/"));
        assert_eq!(url.as_deref(), Some("https://example.com/"));
    }

    proptest! {
        #[test]
        fn dates_follow_each_other(day in -1_000_000_i64..1_000_000) {
            let today = CivilDate::from_epoch_day(day);
            let tomorrow = CivilDate::from_epoch_day(day + 1);
            prop_assert!(tomorrow > today);
            prop_assert!((1..=12).contains(&today.month) && (1..=31).contains(&today.day));
            prop_assert!(tomorrow.day == today.day + 1 || tomorrow.day == 1);
        }

        #[test]
        fn grouping_loses_no_visit(
            times in proptest::collection::vec(any::<i64>(), 0..40),
            offset in -720_i32..840,
        ) {
            let entries: Vec<_> = times.iter().zip(0..).map(|(at, id)| visit(id, Timestamp(*at))).collect();
            let groups = group_by_day(&entries, NOW, offset);
            let count: usize = groups.iter().map(|day| day.entries.len()).sum();
            prop_assert_eq!(count, entries.len());
        }
    }
}
