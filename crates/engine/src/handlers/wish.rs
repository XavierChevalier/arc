//! What the user wants of a download, as opposed to what Chromium does with it.

use solstice_application::ports::engine::TransferState;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Wish {
    #[default]
    Run,
    Pause,
    Cancel,
}

/// An order that did not have its effect.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Correction {
    Pause,
    /// Chromium believes that the download is paused, and would ignore the same order.
    PauseAgain,
    /// A pause was still on its way when the user changed their mind.
    Resume,
    Cancel,
}

/// Chromium takes no order before its first report, and loses those it receives while it gives the
/// file its name: it then says that the download is paused, and goes on receiving.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct Obedience {
    wish: Wish,
    /// Bytes received when Chromium first said that the download is paused.
    paused_at: Option<u64>,
    /// What was on its way when the pause was ordered still counts, so insisting without end would
    /// let the download through, one piece at a time.
    insisted: bool,
}

impl Obedience {
    pub(super) fn wants(&mut self, wish: Wish) {
        // There is no way back from a cancellation.
        if self.wish != Wish::Cancel {
            *self = Self {
                wish,
                ..Self::default()
            };
        }
    }

    pub(super) fn gave_up(&self) -> bool {
        self.wish == Wish::Cancel
    }

    /// What to do about the state Chromium reports.
    pub(super) fn check(&mut self, state: TransferState, received: u64) -> Option<Correction> {
        let is_paused = state == TransferState::Paused;
        if !is_paused && state != TransferState::Running {
            return None;
        }
        match self.wish {
            Wish::Run => is_paused.then_some(Correction::Resume),
            Wish::Cancel => Some(Correction::Cancel),
            Wish::Pause if !is_paused => Some(Correction::Pause),
            Wish::Pause => {
                let goes_on = received > *self.paused_at.get_or_insert(received);
                let again = goes_on && !self.insisted;
                self.insisted |= again;
                again.then_some(Correction::PauseAgain)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use TransferState::{Cancelled, Completed, Interrupted, Paused, Running};

    fn wanting(wish: Wish) -> Obedience {
        let mut obedience = Obedience::default();
        obedience.wants(wish);
        obedience
    }

    #[test]
    fn a_download_nobody_touches_is_left_alone() {
        let mut obedience = Obedience::default();
        for state in [Running, Completed, Cancelled, Interrupted] {
            assert_eq!(obedience.check(state, 10), None);
        }
    }

    #[test]
    fn a_pause_that_comes_after_the_user_resumed_does_not_last() {
        let mut obedience = wanting(Wish::Pause);
        obedience.wants(Wish::Run);
        assert_eq!(obedience.check(Paused, 10), Some(Correction::Resume));
        assert_eq!(obedience.check(Running, 10), None);
    }

    #[test]
    fn an_order_given_too_early_is_repeated() {
        assert_eq!(
            wanting(Wish::Pause).check(Running, 0),
            Some(Correction::Pause)
        );
        assert_eq!(
            wanting(Wish::Cancel).check(Running, 0),
            Some(Correction::Cancel)
        );
        assert_eq!(
            wanting(Wish::Cancel).check(Paused, 0),
            Some(Correction::Cancel)
        );
    }

    #[test]
    fn a_pause_that_does_not_stop_anything_is_ordered_once_more() {
        let mut obedience = wanting(Wish::Pause);
        assert_eq!(obedience.check(Paused, 100), None);
        assert_eq!(obedience.check(Paused, 100), None);
        assert_eq!(obedience.check(Paused, 200), Some(Correction::PauseAgain));
        assert_eq!(obedience.check(Paused, 250), None);
    }

    #[test]
    fn a_download_paused_again_later_is_watched_again() {
        let mut obedience = wanting(Wish::Pause);
        obedience.check(Paused, 100);
        obedience.check(Paused, 200);
        obedience.wants(Wish::Run);
        assert_eq!(obedience.check(Running, 300), None);
        obedience.wants(Wish::Pause);
        assert_eq!(obedience.check(Paused, 400), None);
        assert_eq!(obedience.check(Paused, 500), Some(Correction::PauseAgain));
    }

    #[test]
    fn a_cancelled_download_cannot_be_brought_back() {
        let mut obedience = wanting(Wish::Cancel);
        obedience.wants(Wish::Run);
        assert!(obedience.gave_up());
        assert_eq!(obedience.check(Running, 1), Some(Correction::Cancel));
    }

    #[test]
    fn nothing_is_asked_of_a_finished_download() {
        for wish in [Wish::Pause, Wish::Cancel] {
            for state in [Completed, Cancelled, Interrupted] {
                assert_eq!(wanting(wish).check(state, 10), None);
            }
        }
    }
}
