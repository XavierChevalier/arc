use super::Selection;

/// A part of the text replaced by another.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Change {
    pub at: usize,
    pub removed: String,
    pub inserted: String,
    /// What was selected before, and after.
    pub selections: [Selection; 2],
}

/// Changes of the same kind that follow each other are undone together.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Typing,
    Erasing,
    /// Undone on its own: a paste, a replacement.
    Single,
}

#[derive(Debug, Default)]
pub(super) struct History {
    done: Vec<Change>,
    undone: Vec<Change>,
    /// The kind of the last change, as long as nothing came in between.
    open: Option<Kind>,
}

impl History {
    const LENGTH: usize = 400;

    pub(super) fn record(&mut self, change: Change, kind: Kind) {
        self.undone.clear();
        let follows = self.open == Some(kind) && kind != Kind::Single;
        self.open = Some(kind);
        if let Some(last) = self.done.last_mut().filter(|_| follows)
            && last.absorb(&change)
        {
            return;
        }
        if self.done.len() == Self::LENGTH {
            self.done.remove(0);
        }
        self.done.push(change);
    }

    /// The next change will not be undone along with the last one.
    pub(super) fn close_step(&mut self) {
        self.open = None;
    }

    pub(super) fn undo(&mut self) -> Option<Change> {
        self.open = None;
        let change = self.done.pop()?;
        self.undone.push(change.clone());
        Some(change.reversed())
    }

    pub(super) fn redo(&mut self) -> Option<Change> {
        self.open = None;
        let change = self.undone.pop()?;
        self.done.push(change.clone());
        Some(change)
    }
}

impl Change {
    fn reversed(self) -> Self {
        let [before, after] = self.selections;
        Self {
            at: self.at,
            removed: self.inserted,
            inserted: self.removed,
            selections: [after, before],
        }
    }

    /// Makes one change of two, if they touch and belong to the same word.
    fn absorb(&mut self, next: &Self) -> bool {
        let goes_on = next.removed.is_empty() && next.at == self.at + self.inserted.len();
        let new_word = !next.inserted.starts_with(char::is_whitespace)
            && self.inserted.ends_with(char::is_whitespace);
        if goes_on && !next.inserted.is_empty() && !new_word {
            self.inserted.push_str(&next.inserted);
        } else if next.inserted.is_empty() && self.inserted.is_empty() {
            if next.at + next.removed.len() == self.at {
                self.removed.insert_str(0, &next.removed);
                self.at = next.at;
            } else if next.at == self.at {
                self.removed.push_str(&next.removed);
            } else {
                return false;
            }
        } else {
            return false;
        }
        self.selections[1] = next.selections[1];
        true
    }
}
