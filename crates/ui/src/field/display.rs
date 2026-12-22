use super::boundaries::snap;
use std::ops::Range;
use unicode_segmentation::UnicodeSegmentation;

/// The sign that hides a letter of a password.
const MASK: &str = "•";

/// What is on screen for a text being edited: hidden letters, letters being composed, and the end
/// of the word that the application guesses.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Display {
    pub text: String,
    /// The text being composed with an input method.
    pub composed: Range<usize>,
    /// Where the guess starts.
    pub guess: usize,
    masked: bool,
}

impl Display {
    pub(crate) fn new(value: &str, masked: bool) -> Self {
        let text = if masked {
            MASK.repeat(value.graphemes(true).count())
        } else {
            value.to_owned()
        };
        Self {
            composed: 0..0,
            guess: text.len(),
            text,
            masked,
        }
    }

    /// Adds what is being composed at the caret.
    #[must_use]
    pub(crate) fn composing(mut self, value: &str, caret: usize, composed: &str) -> Self {
        let at = self.from_value(value, caret);
        self.text.insert_str(at, composed);
        self.composed = at..at + composed.len();
        self.guess = self.text.len();
        self
    }

    /// Adds a guess at the end.
    #[must_use]
    pub(crate) fn guessing(mut self, guess: &str) -> Self {
        self.text.push_str(guess);
        self
    }

    /// A place in the value, on screen. The caret comes before what is composed.
    #[expect(clippy::wrong_self_convention, reason = "from the value to the screen")]
    pub(crate) fn from_value(&self, value: &str, at: usize) -> usize {
        let at = at.min(value.len());
        let shown = if self.masked {
            MASK.len() * value[..at].graphemes(true).count()
        } else {
            at
        };
        let after = !self.composed.is_empty() && shown > self.composed.start;
        shown + if after { self.composed.len() } else { 0 }
    }

    /// A place on screen, in the value.
    pub(crate) fn to_value(&self, value: &str, at: usize) -> usize {
        let at = if at <= self.composed.start {
            at
        } else {
            at.saturating_sub(self.composed.len())
                .max(self.composed.start)
        };
        if !self.masked {
            return snap(value, at.min(value.len()));
        }
        let mut graphemes = value.grapheme_indices(true).skip(at / MASK.len());
        graphemes
            .next()
            .map_or(value.len(), |(position, _)| position)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn a_password_shows_as_many_dots_as_letters() {
        assert_eq!(Display::new("né👍", true).text, "•••");
    }

    #[test]
    fn what_is_composed_appears_at_the_caret() {
        let display = Display::new("ab", false).composing("ab", 1, "に");
        assert_eq!(display.text, "aにb");
        assert_eq!(display.from_value("ab", 1), 1);
        assert_eq!(display.from_value("ab", 2), 5);
        assert_eq!(display.to_value("ab", 4), 1);
        assert_eq!(display.to_value("ab", 5), 2);
    }

    proptest! {
        #[test]
        fn places_survive_the_way_to_the_screen_and_back(
            value in "[aé👍]{0,8}", at in 0_usize..40, masked in any::<bool>(),
            caret in 0_usize..40, composed in "[xに]{0,3}",
        ) {
            let place = |at: usize| snap(&value, at.min(value.len()));
            let display = Display::new(&value, masked).composing(&value, place(caret), &composed);
            let shown = display.from_value(&value, place(at));
            prop_assert_eq!(display.to_value(&value, shown), place(at));
        }
    }
}
