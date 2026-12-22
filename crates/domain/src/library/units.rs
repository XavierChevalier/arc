//! Sizes and durations as people read them.
//!
//! These are formats rather than sentences, which is why they live here and not in the catalogue
//! of the interface.

use crate::time::{HOUR, MINUTE, SECOND};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum UnitLanguage {
    #[default]
    English,
    French,
}

/// Keeps a number and its unit on the same line.
const NO_BREAK_SPACE: char = '\u{a0}';
/// Decimal units, as in the file managers of both systems.
const STEP: u64 = 1_000;
const ENGLISH_UNITS: [&str; 6] = ["kB", "MB", "GB", "TB", "PB", "EB"];
const FRENCH_UNITS: [&str; 6] = ["ko", "Mo", "Go", "To", "Po", "Eo"];

/// Three significant digits at most: "847 bytes", "1.5 MB", "24 GB".
pub fn human_size(bytes: u64, language: UnitLanguage) -> String {
    if bytes < STEP {
        return format!("{bytes}{NO_BREAK_SPACE}{}", byte_word(bytes, language));
    }
    let units = match language {
        UnitLanguage::English => ENGLISH_UNITS,
        UnitLanguage::French => FRENCH_UNITS,
    };
    // Tenths of the current unit. Whole numbers: no size is ever off by a floating point error.
    let mut unit = 0;
    let mut scale = STEP;
    let mut tenths = in_tenths(bytes, scale);
    // Decided on the rounded value, so that 999 999 bytes read "1 MB" and not "1000 kB".
    while tenths >= u128::from(STEP) * 10 - 5 && unit + 1 < units.len() {
        unit += 1;
        scale = scale.saturating_mul(STEP);
        tenths = in_tenths(bytes, scale);
    }
    let number = if tenths >= 100 {
        ((tenths + 5) / 10).to_string()
    } else if tenths.is_multiple_of(10) {
        (tenths / 10).to_string()
    } else {
        let mark = match language {
            UnitLanguage::English => '.',
            UnitLanguage::French => ',',
        };
        format!("{}{mark}{}", tenths / 10, tenths % 10)
    };
    format!("{number}{NO_BREAK_SPACE}{}", units[unit])
}

/// "2.4 MB/s"
pub fn human_speed(bytes_per_second: f64, language: UnitLanguage) -> String {
    // The conversion saturates: a negative or meaningless speed reads as zero.
    format!(
        "{}/s",
        human_size(bytes_per_second.round() as u64, language)
    )
}

/// "45 s", "12 min", "1 h 05 min". Rounded up: a wait that ends early is a pleasant surprise.
pub fn human_duration(millis: i64) -> String {
    let millis = millis.max(0);
    let up = |unit: i64| millis / unit + i64::from(millis % unit != 0);
    if up(SECOND) < 60 {
        return format!("{}{NO_BREAK_SPACE}s", up(SECOND));
    }
    let minutes = up(MINUTE);
    let hours = minutes / (HOUR / MINUTE);
    match (hours, minutes % (HOUR / MINUTE)) {
        (0, minutes) => format!("{minutes}{NO_BREAK_SPACE}min"),
        (hours, 0) => format!("{hours}{NO_BREAK_SPACE}h"),
        (hours, minutes) => {
            format!("{hours}{NO_BREAK_SPACE}h{NO_BREAK_SPACE}{minutes:02}{NO_BREAK_SPACE}min")
        }
    }
}

fn in_tenths(bytes: u64, scale: u64) -> u128 {
    (u128::from(bytes) * 10 + u128::from(scale) / 2) / u128::from(scale)
}

fn byte_word(bytes: u64, language: UnitLanguage) -> &'static str {
    match (language, bytes) {
        (UnitLanguage::English, 1) => "byte",
        (UnitLanguage::English, _) => "bytes",
        // Zero is singular in French.
        (UnitLanguage::French, 0 | 1) => "octet",
        (UnitLanguage::French, _) => "octets",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use UnitLanguage::{English, French};
    use proptest::prelude::*;

    fn size(bytes: u64, language: UnitLanguage) -> String {
        human_size(bytes, language).replace(NO_BREAK_SPACE, " ")
    }

    #[test]
    fn small_sizes_are_counted_one_by_one() {
        for (bytes, english, french) in [
            (0, "0 bytes", "0 octet"),
            (1, "1 byte", "1 octet"),
            (999, "999 bytes", "999 octets"),
        ] {
            assert_eq!(size(bytes, English), english);
            assert_eq!(size(bytes, French), french);
        }
    }

    #[test]
    fn larger_sizes_keep_the_digits_that_matter() {
        for (bytes, english, french) in [
            (1_000, "1 kB", "1 ko"),
            (1_540_000, "1.5 MB", "1,5 Mo"),
            (24_400_000_000, "24 GB", "24 Go"),
            (847_000_000_000_000, "847 TB", "847 To"),
            (u64::MAX, "18 EB", "18 Eo"),
        ] {
            assert_eq!(size(bytes, English), english);
            assert_eq!(size(bytes, French), french);
        }
    }

    #[test]
    fn rounding_moves_to_the_next_unit_instead_of_writing_a_thousand() {
        assert_eq!(size(999_999, English), "1 MB");
        assert_eq!(size(9_960, English), "10 kB");
        assert_eq!(size(999_400, English), "999 kB");
    }

    #[test]
    fn a_speed_is_a_size_per_second() {
        let speed = |value| human_speed(value, French).replace(NO_BREAK_SPACE, " ");
        assert_eq!(speed(2_400_000.4), "2,4 Mo/s");
        assert_eq!(speed(f64::NAN), "0 octet/s");
    }

    #[test]
    fn a_duration_is_rounded_up_to_what_matters() {
        for (millis, expected) in [
            (-5, "0 s"),
            (1, "1 s"),
            (59_000, "59 s"),
            (59_001, "1 min"),
            (61 * SECOND, "2 min"),
            (HOUR, "1 h"),
            (HOUR + 4 * MINUTE + 1, "1 h 05 min"),
        ] {
            let text = human_duration(millis).replace(NO_BREAK_SPACE, " ");
            assert_eq!(text, expected, "{millis}");
        }
    }

    proptest! {
        #[test]
        fn a_size_is_short_whatever_its_magnitude(bytes in any::<u64>()) {
            let digits = size(bytes, English).chars().filter(char::is_ascii_digit).count();
            prop_assert!((1..=3).contains(&digits));
        }

        #[test]
        fn any_duration_can_be_written(millis in any::<i64>()) {
            prop_assert!(!human_duration(millis).is_empty());
        }
    }
}
