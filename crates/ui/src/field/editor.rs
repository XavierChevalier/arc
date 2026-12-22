use super::boundaries::{
    next_grapheme, next_word, paragraph_at, previous_grapheme, previous_word, snap,
};
use super::history::{Change, History, Kind};
use std::ops::Range;

/// The selected text, from the place where the selection started to the caret.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Selection {
    pub anchor: usize,
    pub caret: usize,
}

impl Selection {
    pub(crate) fn at(caret: usize) -> Self {
        Self {
            anchor: caret,
            caret,
        }
    }

    pub(crate) fn range(self) -> Range<usize> {
        self.anchor.min(self.caret)..self.anchor.max(self.caret)
    }

    pub(crate) fn is_empty(self) -> bool {
        self.anchor == self.caret
    }
}

/// Where a movement or a deletion goes, without knowing how the text is laid out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Step {
    Grapheme,
    Word,
    Paragraph,
    Document,
}

/// A text being edited.
#[derive(Debug, Default)]
pub(crate) struct Editor {
    text: String,
    selection: Selection,
    history: History,
}

impl Editor {
    pub(crate) fn new(text: &str) -> Self {
        Self {
            text: text.to_owned(),
            selection: Selection::at(text.len()),
            history: History::default(),
        }
    }

    pub(crate) fn text(&self) -> &str {
        &self.text
    }

    pub(crate) fn selection(&self) -> Selection {
        self.selection
    }

    pub(crate) fn selected(&self) -> &str {
        &self.text[self.selection.range()]
    }

    pub(crate) fn select(&mut self, anchor: usize, caret: usize) {
        let [anchor, caret] = [anchor, caret].map(|at| snap(&self.text, at.min(self.text.len())));
        self.selection = Selection { anchor, caret };
        self.history.close_step();
    }

    pub(crate) fn select_all(&mut self) {
        self.select(0, self.text.len());
    }

    /// Moves the caret there, keeping the other end of the selection if `extend`.
    pub(crate) fn move_to(&mut self, caret: usize, extend: bool) {
        let anchor = if extend { self.selection.anchor } else { caret };
        self.select(anchor, caret);
    }

    /// The place a step away from the caret.
    pub(crate) fn destination(&self, step: Step, forward: bool) -> usize {
        let (text, caret) = (&self.text, self.selection.caret);
        match (step, forward) {
            (Step::Grapheme, false) => previous_grapheme(text, caret),
            (Step::Grapheme, true) => next_grapheme(text, caret),
            (Step::Word, false) => previous_word(text, caret),
            (Step::Word, true) => next_word(text, caret),
            (Step::Paragraph, false) => paragraph_at(text, caret).start,
            (Step::Paragraph, true) => paragraph_at(text, caret).end,
            (Step::Document, false) => 0,
            (Step::Document, true) => text.len(),
        }
    }

    /// Replaces the selection. Returns whether the text changed.
    pub(crate) fn insert(&mut self, inserted: &str) -> bool {
        let typed = self.selection.is_empty() && next_grapheme(inserted, 0) == inserted.len();
        let kind = if typed { Kind::Typing } else { Kind::Single };
        self.replace(self.selection.range(), inserted, kind)
    }

    /// Erases the selection, or else everything up to `destination`.
    pub(crate) fn erase_to(&mut self, destination: usize) -> bool {
        if self.selection.is_empty() {
            let caret = self.selection.caret;
            self.replace(
                caret.min(destination)..caret.max(destination),
                "",
                Kind::Erasing,
            )
        } else {
            self.replace(self.selection.range(), "", Kind::Single)
        }
    }

    /// Changes the whole text on behalf of the application. The caret stays by the same words.
    pub(crate) fn set_text(&mut self, text: &str) {
        if self.text == text {
            return;
        }
        let (kept_before, kept_after) = common_ends(&self.text, text);
        let old = kept_before..self.text.len() - kept_after;
        let new = &text[kept_before..text.len() - kept_after];
        let follow = |at: usize| {
            if at <= old.start {
                at
            } else if at >= old.end {
                at - old.len() + new.len()
            } else {
                kept_before + new.len()
            }
        };
        let selection = Selection {
            anchor: follow(self.selection.anchor),
            caret: follow(self.selection.caret),
        };
        self.replace(old, new, Kind::Single);
        self.select(selection.anchor, selection.caret);
    }

    pub(crate) fn undo(&mut self) -> bool {
        let change = self.history.undo();
        change.map(|change| self.apply(&change)).is_some()
    }

    pub(crate) fn redo(&mut self) -> bool {
        let change = self.history.redo();
        change.map(|change| self.apply(&change)).is_some()
    }

    fn replace(&mut self, range: Range<usize>, inserted: &str, kind: Kind) -> bool {
        if self.text[range.clone()] == *inserted {
            return false;
        }
        let change = Change {
            at: range.start,
            removed: self.text[range.clone()].to_owned(),
            inserted: inserted.to_owned(),
            selections: [self.selection, Selection::at(range.start + inserted.len())],
        };
        self.apply(&change);
        self.history.record(change, kind);
        true
    }

    fn apply(&mut self, change: &Change) {
        let end = change.at + change.removed.len();
        self.text.replace_range(change.at..end, &change.inserted);
        // What was inserted may join its neighbours into a single letter.
        let [_, Selection { anchor, caret }] = change.selections;
        let [anchor, caret] = [anchor, caret].map(|at| snap(&self.text, at));
        self.selection = Selection { anchor, caret };
    }
}

/// How many bytes two texts share at their start, and then at their end.
fn common_ends(a: &str, b: &str) -> (usize, usize) {
    let same = |pairs: &mut dyn Iterator<Item = (char, char)>| -> usize {
        let same = pairs.take_while(|(a, b)| a == b);
        same.map(|(letter, _)| letter.len_utf8()).sum()
    };
    let start = same(&mut a.chars().zip(b.chars()));
    let end = same(&mut a[start..].chars().rev().zip(b[start..].chars().rev()));
    (start, end)
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn type_words(editor: &mut Editor, words: &str) {
        for letter in words.chars() {
            editor.insert(&letter.to_string());
        }
    }

    #[test]
    fn undo_takes_back_one_word_at_a_time() {
        let mut editor = Editor::new("");
        type_words(&mut editor, "one two");
        editor.undo();
        assert_eq!(editor.text(), "one ");
        editor.undo();
        assert_eq!(editor.text(), "");
        assert!(!editor.undo());
        editor.redo();
        editor.redo();
        assert_eq!(editor.text(), "one two");
        assert!(!editor.redo());
    }

    #[test]
    fn moving_the_caret_starts_a_new_step() {
        let mut editor = Editor::new("");
        type_words(&mut editor, "ab");
        editor.move_to(0, false);
        type_words(&mut editor, "cd");
        editor.undo();
        assert_eq!(editor.text(), "ab");
        assert_eq!(editor.selection(), Selection::at(0));
    }

    #[test]
    fn typing_after_an_undo_forgets_what_was_undone() {
        let mut editor = Editor::new("");
        type_words(&mut editor, "ab");
        editor.undo();
        type_words(&mut editor, "c");
        assert!(!editor.redo());
        assert_eq!(editor.text(), "c");
    }

    #[test]
    fn letters_erased_in_a_row_come_back_together() {
        let mut editor = Editor::new("three");
        for _ in 0..3 {
            editor.erase_to(editor.destination(Step::Grapheme, false));
        }
        assert_eq!(editor.text(), "th");
        editor.undo();
        assert_eq!(editor.text(), "three");
        assert_eq!(editor.selection(), Selection::at(5));
    }

    #[test]
    fn a_replaced_selection_is_selected_again_by_undo() {
        let mut editor = Editor::new("one two");
        editor.select(0, 3);
        editor.insert("1");
        assert_eq!(editor.text(), "1 two");
        editor.undo();
        assert_eq!(editor.selected(), "one");
    }

    #[test]
    fn the_caret_follows_its_words_when_the_application_changes_the_text() {
        let mut editor = Editor::new("one two");
        editor.select(4, 7);
        editor.set_text("zero one two");
        assert_eq!(editor.selected(), "two");
        editor.set_text("nothing");
        assert!(editor.selection().caret <= 7);
    }

    #[test]
    fn an_accent_typed_alone_joins_the_letter_before() {
        let mut editor = Editor::new("e");
        editor.insert("\u{301}");
        assert_eq!(editor.destination(Step::Grapheme, false), 0);
    }

    #[derive(Clone, Debug)]
    enum Act {
        Insert(String),
        Move(usize, bool),
        Erase(Step, bool),
        Set(String),
        Undo,
        Redo,
    }

    fn act() -> impl Strategy<Value = Act> {
        let step = prop::sample::select(vec![Step::Grapheme, Step::Word, Step::Paragraph]);
        prop_oneof![
            "[ab é👍\\n]{0,3}".prop_map(Act::Insert),
            (0_usize..30, any::<bool>()).prop_map(|(at, extend)| Act::Move(at, extend)),
            (step, any::<bool>()).prop_map(|(step, forward)| Act::Erase(step, forward)),
            "[ab é👍\\n]{0,6}".prop_map(Act::Set),
            Just(Act::Undo),
            Just(Act::Redo),
        ]
    }

    fn perform(editor: &mut Editor, act: &Act) {
        match act {
            Act::Insert(text) => drop(editor.insert(text)),
            Act::Move(at, extend) => editor.move_to(*at, *extend),
            Act::Erase(step, forward) => {
                let to = editor.destination(*step, *forward);
                editor.erase_to(to);
            }
            Act::Set(text) => editor.set_text(text),
            Act::Undo => drop(editor.undo()),
            Act::Redo => drop(editor.redo()),
        }
    }

    proptest! {
        #[test]
        fn undoing_everything_gives_the_first_text_back(
            text in "[ab é\\n]{0,10}", acts in prop::collection::vec(act(), 0..30),
        ) {
            let mut editor = Editor::new(&text);
            for act in &acts {
                perform(&mut editor, act);
                let Selection { anchor, caret } = editor.selection();
                prop_assert_eq!(snap(editor.text(), caret), caret);
                prop_assert_eq!(snap(editor.text(), anchor), anchor);
            }
            let last = editor.text().to_owned();
            let mut steps = 0;
            while editor.undo() {
                steps += 1;
            }
            // Redo first: what was undone at the end of the acts would come back too.
            for _ in 0..steps {
                editor.redo();
            }
            prop_assert_eq!(editor.text(), last);
            while editor.undo() {}
            prop_assert_eq!(editor.text(), text);
        }
    }
}
