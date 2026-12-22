use crate::element::Field;
use crate::field::{Display, Editor, paragraph_at, word_at};
use crate::time::{Time, Wake};
use std::ops::Range;

/// How long the caret stays visible, then hidden, in milliseconds.
const BLINK: f64 = 530.0;
/// Without any key for this long, the caret stops blinking so that the computer can rest.
const STILL_AFTER: f64 = 10.0 * BLINK;

/// What a field remembers between two views.
#[derive(Debug, Default)]
pub(in crate::ui) struct FieldState {
    pub editor: Editor,
    /// Text being composed with an input method, and the caret or the selected part in it.
    pub composed: Option<(String, Option<(usize, usize)>)>,
    /// The user has just erased something: guessing the end again would be in the way.
    pub erased: bool,
    /// Where the caret would like to be while it goes from line to line.
    pub column: Option<f32>,
    /// The last time the user did something.
    pub active: Time,
    /// The caret must be brought into view.
    pub reveal: bool,
    /// Got the focus since the last frame.
    pub fresh: bool,
    pub grip: Option<Grip>,
}

/// A selection being made with the pointer.
#[derive(Clone, Debug)]
pub(in crate::ui) struct Grip {
    /// The first word or letter selected: it always stays so.
    origin: Range<usize>,
    unit: Unit,
    /// A simple click must select everything.
    pub all: bool,
}

#[derive(Clone, Copy, Debug)]
enum Unit {
    Letter,
    Word,
    Paragraph,
}

impl Unit {
    fn around(self, text: &str, at: usize) -> Range<usize> {
        match self {
            Self::Letter => at..at,
            Self::Word => word_at(text, at),
            Self::Paragraph => paragraph_at(text, at),
        }
    }
}

impl FieldState {
    pub(super) fn new(value: &str) -> Self {
        Self {
            editor: Editor::new(value),
            ..Self::default()
        }
    }

    /// Takes the text of the view, which always has the last word.
    pub(super) fn sync(&mut self, value: &str) {
        if self.editor.text() != value {
            self.editor.set_text(value);
            self.composed = None;
            self.reveal = true;
        }
    }

    pub(super) fn touch(&mut self, now: Time) {
        self.active = now;
        self.reveal = true;
        self.column = None;
    }

    /// The end of the text proposed by the application, if this is the moment to show it.
    pub(super) fn guess<'f, M>(&self, field: &'f Field<M>, focused: bool) -> &'f str {
        let selection = self.editor.selection();
        let at_end = selection.is_empty() && selection.caret == self.editor.text().len();
        let plain = !field.masked && self.composed.is_none() && !self.erased;
        // After a key and before the next view, the proposal is for a text that is gone.
        let current = self.editor.text() == field.value;
        if focused && at_end && plain && current && field.is_editable() {
            &field.completion
        } else {
            ""
        }
    }

    pub(super) fn display<M>(&self, field: &Field<M>, focused: bool) -> Display {
        let text = self.editor.text();
        let display = Display::new(text, field.masked);
        match &self.composed {
            Some((composed, _)) => display.composing(text, self.editor.selection().caret, composed),
            None => display.guessing(self.guess(field, focused)),
        }
    }

    /// The caret among what is displayed.
    pub(super) fn shown_caret(&self, display: &Display) -> usize {
        if let Some((_, Some((_, end)))) = self.composed {
            return display.composed.start + end.min(display.composed.len());
        }
        display.from_value(self.editor.text(), self.editor.selection().caret)
    }

    /// Whether the caret is in the visible half of its blinking, and when that changes.
    pub(super) fn blink(&self, now: Time) -> (bool, Wake) {
        let elapsed = now.since(self.active);
        if elapsed >= STILL_AFTER {
            return (true, Wake::Idle);
        }
        let phase = (elapsed / BLINK).floor();
        (
            phase % 2.0 < 1.0,
            Wake::At(self.active + (phase + 1.0) * BLINK),
        )
    }

    /// The button goes down at a place of the text, for the first, second or third time.
    pub(super) fn grab(&mut self, at: usize, clicks: u8, extend: bool, select_all: bool) {
        let unit = match clicks % 3 {
            1 => Unit::Letter,
            2 => Unit::Word,
            _ => Unit::Paragraph,
        };
        let origin = if extend {
            let anchor = self.editor.selection().anchor;
            anchor..anchor
        } else {
            unit.around(self.editor.text(), at)
        };
        let all = select_all && clicks == 1 && !extend;
        self.grip = Some(Grip { origin, unit, all });
        self.stretch(at);
    }

    /// Selects from the origin of the grip to this place, by whole words if it started so.
    pub(super) fn stretch(&mut self, at: usize) {
        let Some(Grip { origin, unit, .. }) = &self.grip else {
            return;
        };
        let reached = unit.around(self.editor.text(), at);
        let (anchor, caret) = if reached.start < origin.start {
            (origin.end, reached.start)
        } else {
            (origin.start, reached.end.max(origin.end))
        };
        self.editor.select(anchor, caret);
    }

    pub(super) fn release(&mut self) {
        let all = self.grip.take().is_some_and(|grip| grip.all);
        if all && self.editor.selection().is_empty() {
            self.editor.select_all();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dragging_after_a_double_click_goes_word_by_word() {
        let mut state = FieldState::new("one two three");
        state.grab(5, 2, false, false);
        assert_eq!(state.editor.selected(), "two");
        state.stretch(9);
        assert_eq!(state.editor.selected(), "two three");
        state.stretch(1);
        assert_eq!(state.editor.selected(), "one two");
    }

    #[test]
    fn shift_and_a_click_extend_the_selection() {
        let mut state = FieldState::new("one two");
        state.editor.move_to(0, false);
        state.grab(3, 1, true, false);
        assert_eq!(state.editor.selected(), "one");
    }

    #[test]
    fn the_caret_blinks_then_stays() {
        let state = FieldState::new("");
        let at = |millis| state.blink(Time::from_millis(millis));
        assert_eq!(at(0.0), (true, Wake::At(Time::from_millis(BLINK))));
        assert_eq!(
            at(BLINK + 1.0),
            (false, Wake::At(Time::from_millis(2.0 * BLINK)))
        );
        assert_eq!(at(STILL_AFTER), (true, Wake::Idle));
    }
}
