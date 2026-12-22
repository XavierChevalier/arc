//! The time zone of the user.

use jiff::tz::TimeZone;
use solstice_domain::time::Timestamp;

/// How many minutes the clocks of the user are ahead of universal time at this moment, daylight
/// saving included. Follows a computer that travels.
pub fn utc_offset_minutes(at: Timestamp) -> i32 {
    jiff::Timestamp::from_millisecond(at.0)
        .map_or(0, |at| TimeZone::system().to_offset(at).seconds() / 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clocks_are_never_more_than_a_day_apart() {
        for at in [0, 1_750_000_000_000, i64::MAX] {
            assert!(utc_offset_minutes(Timestamp(at)).abs() < 24 * 60);
        }
    }
}
