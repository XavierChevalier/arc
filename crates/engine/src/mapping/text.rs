//! Bounds on text that comes from pages.

/// Copies at most `limit` characters, without the control characters that would let a page forge
/// line breaks in our interface.
pub(crate) fn clean(text: &str, limit: usize) -> String {
    text.trim()
        .chars()
        .filter(|character| !character.is_control())
        .take(limit)
        .collect()
}

/// Like [`clean`], for text that may be written on several lines: they become one.
pub(crate) fn one_line(text: &str, limit: usize) -> String {
    clean(
        &text.split_whitespace().collect::<Vec<_>>().join(" "),
        limit,
    )
}

/// Length of `text[..byte]` in UTF-16 units, the unit Chromium counts in. An offset inside a
/// character counts up to the start of that character.
pub(crate) fn utf16_offset(text: &str, byte: usize) -> u32 {
    let units: usize = text
        .char_indices()
        .take_while(|(start, character)| start + character.len_utf8() <= byte)
        .map(|(_, character)| character.len_utf16())
        .sum();
    u32::try_from(units).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn line_breaks_and_surrounding_blanks_are_removed() {
        assert_eq!(clean("  one\ntwo\u{1b}[0m ", 100), "onetwo[0m");
    }

    #[test]
    fn lines_become_words_of_one_line() {
        assert_eq!(one_line("  one\n\ttwo\u{1b} ", 100), "one two");
        assert_eq!(one_line("one\ntwo", 5), "one t");
    }

    #[test]
    fn offsets_count_surrogate_pairs_twice() {
        assert_eq!(utf16_offset("é😀x", "é😀".len()), 3);
    }

    proptest! {
        #[test]
        fn clean_text_is_never_longer_than_asked(text in ".*", limit in 0_usize..40) {
            prop_assert!(clean(&text, limit).chars().count() <= limit);
        }

        #[test]
        fn the_offset_of_the_end_is_the_length(text in ".*") {
            let length = u32::try_from(text.encode_utf16().count()).unwrap();
            prop_assert_eq!(utf16_offset(&text, text.len()), length);
            prop_assert_eq!(utf16_offset(&text, usize::MAX), length);
        }
    }
}
