//! The first document of a page opened by another one.
//!
//! Chromium starts loading it at once, so its request waits until our scripts are in place.

use crate::locks::lock;
use cef::{Callback, ImplCallback};
use std::sync::Mutex;

/// Holds requests back until it is opened.
#[derive(Default)]
pub(crate) struct Threshold(Mutex<State>);

#[derive(Default)]
enum State {
    /// Requests that came too early.
    Shut(Vec<Callback>),
    /// The page is about to leave the empty document it was created with.
    Open,
    #[default]
    Crossed,
}

impl Threshold {
    pub(crate) fn shut(&self) {
        *lock(&self.0) = State::Shut(Vec::new());
    }

    /// Whether the request has to wait for `callback`.
    pub(crate) fn holds(&self, callback: Option<&mut Callback>) -> bool {
        match (&mut *lock(&self.0), callback) {
            (State::Shut(waiting), Some(callback)) => {
                waiting.push(callback.clone());
                true
            }
            _ => false,
        }
    }

    pub(crate) fn open(&self) {
        let mut state = lock(&self.0);
        let waiting = match &mut *state {
            State::Shut(waiting) => std::mem::take(waiting),
            State::Open | State::Crossed => return,
        };
        *state = State::Open;
        drop(state);
        for callback in waiting {
            callback.cont();
        }
    }

    /// A document arrived. Tells whether it is the first.
    pub(crate) fn cross(&self) -> bool {
        !matches!(std::mem::take(&mut *lock(&self.0)), State::Crossed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_opened_by_the_application_has_nothing_to_cross() {
        let threshold = Threshold::default();
        assert!(!threshold.cross());
        threshold.open();
        assert!(!threshold.cross());
    }

    #[test]
    fn the_first_document_is_told_from_the_next_ones() {
        let threshold = Threshold::default();
        threshold.shut();
        threshold.open();
        assert_eq!(
            [threshold.cross(), threshold.cross(), threshold.cross()],
            [true, false, false]
        );
    }

    #[test]
    fn opening_late_does_not_bring_the_first_document_back() {
        let threshold = Threshold::default();
        threshold.shut();
        threshold.open();
        threshold.cross();
        threshold.open();
        assert!(!threshold.cross());
    }
}
