//! Places where a caret may stop. Everything is in bytes, always between two graphemes: what a
//! person sees as one letter is never cut.

use std::ops::Range;
use unicode_segmentation::{GraphemeCursor, UnicodeSegmentation};

pub(crate) fn previous_grapheme(text: &str, at: usize) -> usize {
    let mut cursor = GraphemeCursor::new(at, text.len(), true);
    cursor.prev_boundary(text, 0).ok().flatten().unwrap_or(0)
}

pub(super) fn next_grapheme(text: &str, at: usize) -> usize {
    let mut cursor = GraphemeCursor::new(at, text.len(), true);
    let next = cursor.next_boundary(text, 0).ok().flatten();
    next.unwrap_or(text.len())
}

/// The closest place at or before `at` where a caret may stop.
pub(super) fn snap(text: &str, at: usize) -> usize {
    let at = text.floor_char_boundary(at);
    let mut cursor = GraphemeCursor::new(at, text.len(), true);
    if cursor.is_boundary(text, 0) == Ok(true) {
        at
    } else {
        previous_grapheme(text, at)
    }
}

fn is_word(part: &str) -> bool {
    part.chars().any(char::is_alphanumeric)
}

/// The start of the word before the caret.
pub(super) fn previous_word(text: &str, at: usize) -> usize {
    let mut words = text[..at].split_word_bound_indices().rev();
    words
        .find(|(_, part)| is_word(part))
        .map_or(0, |(start, _)| start)
}

/// The end of the word after the caret.
pub(super) fn next_word(text: &str, at: usize) -> usize {
    let mut words = text[at..].split_word_bound_indices();
    let word = words.find(|(_, part)| is_word(part));
    word.map_or(text.len(), |(start, part)| at + start + part.len())
}

/// What a double click selects: the word, the spaces or the sign under the pointer.
pub(crate) fn word_at(text: &str, at: usize) -> Range<usize> {
    let mut parts = text.split_word_bound_indices().peekable();
    while let Some((start, part)) = parts.next() {
        let end = start + part.len();
        // Past the last word of a line, the word rather than the line break.
        let last = parts
            .peek()
            .is_none_or(|(_, next)| next.starts_with(['\n', '\r']));
        if at < end || (at == end && last) {
            return start..end;
        }
    }
    text.len()..text.len()
}

/// The text between two line breaks, without them.
pub(crate) fn paragraph_at(text: &str, at: usize) -> Range<usize> {
    let start = text[..at].rfind('\n').map_or(0, |position| position + 1);
    let end = text[at..]
        .find('\n')
        .map_or(text.len(), |position| at + position);
    start..end
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn a_family_is_one_letter() {
        let text = "a👨‍👩‍👧é";
        let end_of_family = text.len() - "é".len();
        assert_eq!(next_grapheme(text, 1), end_of_family);
        assert_eq!(previous_grapheme(text, end_of_family), 1);
        assert_eq!(snap(text, end_of_family - 1), 1);
    }

    #[test]
    fn words_leave_signs_and_spaces_aside() {
        let text = "one, two  three";
        assert_eq!(next_word(text, 0), 3);
        assert_eq!(next_word(text, 3), 8);
        assert_eq!(previous_word(text, 10), 5);
        assert_eq!(previous_word(text, 5), 0);
        assert_eq!(next_word("...", 0), 3);
        assert_eq!(previous_word("...", 3), 0);
    }

    #[test]
    fn a_double_click_takes_the_whole_word() {
        let text = "one two\nthree";
        assert_eq!(&text[word_at(text, 1)], "one");
        assert_eq!(&text[word_at(text, 3)], " ");
        assert_eq!(&text[word_at(text, 7)], "two");
        assert_eq!(&text[word_at(text, text.len())], "three");
        assert_eq!(word_at("", 0), 0..0);
    }

    #[test]
    fn paragraphs_are_between_line_breaks() {
        let text = "one\n\ntwo";
        assert_eq!(paragraph_at(text, 2), 0..3);
        assert_eq!(paragraph_at(text, 4), 4..4);
        assert_eq!(paragraph_at(text, 5), 5..8);
    }

    proptest! {
        #[test]
        fn a_step_forth_then_back_returns(text in "\\PC{0,20}", at in 0_usize..60) {
            let at = snap(&text, at.min(text.len()));
            if at < text.len() {
                prop_assert_eq!(previous_grapheme(&text, next_grapheme(&text, at)), at);
            }
        }
    }
}
