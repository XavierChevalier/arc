//! Words written by a page, made harmless before they are shown.
//!
//! A page must not be able to push the browser's own words out of sight, to write from right to
//! left over them, or to hide letters in a name.

/// Keeps the lines of a text, without the characters that change how the rest is read.
pub(crate) fn plain(text: &str, limit: usize) -> String {
    let lines = text.lines().map(|line| line.trim_end().chars());
    let mut written = String::new();
    let mut empty_lines = 0;
    for line in lines {
        let line: String = line.filter(|c| is_harmless(*c)).collect();
        if line.trim().is_empty() {
            empty_lines += 1;
            continue;
        }
        if !written.is_empty() {
            // One empty line parts two paragraphs; more of them only make room.
            written.push_str(if empty_lines > 0 { "\n\n" } else { "\n" });
        }
        empty_lines = 0;
        written.push_str(&line);
    }
    cut(written, limit)
}

/// The same on a single line, for a name.
pub(crate) fn plain_line(text: &str, limit: usize) -> String {
    let words = text.split_whitespace().collect::<Vec<_>>().join(" ");
    cut(words.chars().filter(|c| is_harmless(*c)).collect(), limit)
}

fn cut(mut text: String, limit: usize) -> String {
    if let Some((end, _)) = text.char_indices().nth(limit) {
        text.truncate(end);
        text.push('…');
    }
    text
}

fn is_harmless(c: char) -> bool {
    let turns_the_text = matches!(c, '\u{200e}' | '\u{200f}' | '\u{061c}')
        || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}');
    let is_invisible = matches!(c, '\u{ad}' | '\u{200b}' | '\u{2060}' | '\u{feff}')
        || matches!(c, '\u{e0000}'..='\u{e007f}');
    !(c.is_control() || turns_the_text || is_invisible)
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn a_file_name_cannot_hide_its_real_ending() {
        let name = plain_line("invoice\u{202e}fdp.exe", 80);
        assert_eq!(name, "invoicefdp.exe");
    }

    #[test]
    fn empty_lines_cannot_push_the_answers_away() {
        let message = plain("Hello\n\n\n\n\n\n  \nthere\nyou\n\n\n", 100);
        assert_eq!(message, "Hello\n\nthere\nyou");
    }

    #[test]
    fn a_long_message_is_cut() {
        assert_eq!(plain("abcdef", 4), "abcd…");
        assert_eq!(plain("abcd", 4), "abcd");
    }

    proptest! {
        #[test]
        fn whatever_a_page_writes_stays_within_its_limit(text in "\\PC{0,60}|[\\s\\S]{0,60}") {
            for shown in [plain(&text, 20), plain_line(&text, 20)] {
                prop_assert!(shown.chars().count() <= 21);
                prop_assert!(!shown.chars().any(|c| c.is_control() && c != '\n'));
            }
            prop_assert!(!plain_line(&text, 20).contains('\n'));
        }
    }
}
