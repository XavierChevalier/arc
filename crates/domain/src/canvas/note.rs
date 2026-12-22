//! What can be read from a note, and the one change made without typing.

use super::Note;
use super::markdown::{self, Block};
use crate::time::Timestamp;

/// Longer titles are cut: they are shown on one line.
const TITLE_LENGTH: usize = 80;

impl Note {
    /// The title found in the text: its first words, without the marks. `None` for a blank note.
    pub fn title_from_body(&self) -> Option<String> {
        let text = markdown::parse(&self.body)
            .iter()
            .map(Block::plain_text)
            .find(|text| !text.trim().is_empty())?;
        let line = text.lines().map(str::trim).find(|line| !line.is_empty())?;
        Some(cut(line, TITLE_LENGTH))
    }

    /// Words as read: marks and addresses of links do not count.
    pub fn word_count(&self) -> usize {
        markdown::parse(&self.body)
            .iter()
            .map(|block| {
                block
                    .plain_text()
                    .split_whitespace()
                    .filter(|word| word.contains(char::is_alphanumeric))
                    .count()
            })
            .sum()
    }

    /// Ticks or unticks the task written on line `line` of the body, as given by
    /// [`markdown::Task::line`]. Returns whether there was one.
    pub fn toggle_task(&mut self, line: usize, now: Timestamp) -> bool {
        let Some(body) = markdown::with_task_toggled(&self.body, line) else {
            return false;
        };
        self.body = body;
        self.updated_at = now;
        true
    }
}

fn cut(line: &str, length: usize) -> String {
    if line.chars().count() <= length {
        return line.into();
    }
    let kept: String = line.chars().take(length - 1).collect();
    format!("{}…", kept.trim_end())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::NoteId;
    use proptest::prelude::*;

    fn note(body: &str) -> Note {
        Note {
            id: NoteId(1),
            title: String::new(),
            body: body.into(),
            updated_at: Timestamp(0),
        }
    }

    #[test]
    fn the_title_is_the_first_line_without_its_marks() {
        let title = |body| note(body).title_from_body();
        assert_eq!(
            title("\n\n## A *quiet* [week](https://a.example)\n\nText"),
            Some("A quiet week".into())
        );
        assert_eq!(title("First line\nsecond line"), Some("First line".into()));
        assert_eq!(title("---\n- [ ] Buy bread"), Some("Buy bread".into()));
        assert_eq!(title(" \n\t\n"), None);
    }

    #[test]
    fn a_very_long_title_is_cut_between_characters() {
        let title = note(&"é".repeat(200)).title_from_body().unwrap();
        assert_eq!(title.chars().count(), TITLE_LENGTH);
        assert!(title.ends_with('…'));
    }

    #[test]
    fn words_are_counted_as_they_are_read() {
        let body = "# Two words\n\n- **one** - [two three](https://a.example/b)\n\n---\n\n`four`";
        assert_eq!(note("").word_count(), 0);
        assert_eq!(note("a — b").word_count(), 2);
        assert_eq!(note(body).word_count(), 6);
    }

    #[test]
    fn ticking_a_task_changes_that_line_only() {
        let mut note = note("Shopping\n\n- [ ] bread\n- [x] milk\n");
        assert!(note.toggle_task(2, Timestamp(9)));
        assert_eq!(note.body, "Shopping\n\n- [x] bread\n- [x] milk\n");
        assert_eq!(note.updated_at, Timestamp(9));
        assert!(note.toggle_task(3, Timestamp(9)));
        assert_eq!(note.body, "Shopping\n\n- [x] bread\n- [ ] milk\n");
    }

    #[test]
    fn a_line_without_task_is_left_alone() {
        let mut note = note("Shopping\n- bread\n```\n- [ ] code\n```");
        for line in [0, 1, 3, 99] {
            assert!(!note.toggle_task(line, Timestamp(9)));
        }
        assert_eq!(note.updated_at, Timestamp(0));
    }

    proptest! {
        #[test]
        fn toggling_twice_gives_the_same_text_back(
            lines in prop::collection::vec("(> )?([-*+]|1\\.)? ?(\\[[ xX]\\])? ?[a-z]{0,4}", 0..8),
            line in 0_usize..8,
        ) {
            let body = lines.join("\n").replace("[X]", "[x]");
            let mut note = note(&body);
            if note.toggle_task(line, Timestamp(1)) {
                prop_assert_ne!(&note.body, &body);
                prop_assert!(note.toggle_task(line, Timestamp(2)));
            }
            prop_assert_eq!(&note.body, &body);
        }
    }
}
