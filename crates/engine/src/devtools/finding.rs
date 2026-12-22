//! Words looked for in a page. The search of CEF itself counts the results without ever scrolling
//! to them since Chromium 158. Results are told by `FindHandler` either way.

use super::protocol::Command;
use super::worlds::Session;
use crate::locks::lock;
use crate::page::Page;
use serde_json::json;
use std::sync::Arc;

/// Chromium refuses to do anything while it still counts the results of the last request, unless
/// it is told to stop.
#[derive(Debug, Default)]
pub(super) struct Search {
    /// Tells the answers to the current words from those to earlier ones.
    turn: u64,
    busy: bool,
    /// Results to skip once Chromium listens again, backwards if negative.
    steps: i64,
}

impl Search {
    fn begin(&mut self) -> u64 {
        *self = Self {
            turn: self.turn + 1,
            busy: true,
            steps: 0,
        };
        self.turn
    }

    fn end(&mut self) {
        self.begin();
        self.busy = false;
    }

    /// The turn of a step that can be made now.
    fn step(&mut self, forward: bool) -> Option<u64> {
        if self.busy {
            self.steps += if forward { 1 } else { -1 };
            return None;
        }
        self.busy = true;
        Some(self.turn)
    }

    /// The direction of the step to make after an answer, if one was asked for meanwhile.
    fn answered(&mut self, turn: u64) -> Option<bool> {
        if turn != self.turn {
            return None;
        }
        self.busy = self.steps != 0;
        let forward = self.busy.then_some(self.steps > 0);
        self.steps -= self.steps.signum();
        forward
    }
}

impl Page {
    pub(crate) fn find(self: &Arc<Self>, query: &str, forward: bool, next: bool) {
        if next {
            let turn = lock(&self.tools.state).search.step(forward);
            if let Some(turn) = turn {
                self.go_to_result(forward, turn);
            }
            return;
        }
        let turn = lock(&self.tools.state).search.begin();
        self.interrupt_search();
        let first = Command::new("FindInPage.findFirst", json!({ "query": query }));
        self.search(&first, turn);
    }

    pub(crate) fn stop_finding(self: &Arc<Self>) {
        lock(&self.tools.state).search.end();
        self.interrupt_search();
    }

    fn interrupt_search(self: &Arc<Self>) {
        self.tell(&Session::Page, &Command::new("FindInPage.stop", json!({})));
    }

    fn go_to_result(self: &Arc<Self>, forward: bool, turn: u64) {
        let method = if forward {
            "FindInPage.findNext"
        } else {
            "FindInPage.findPrev"
        };
        self.search(&Command::new(method, json!({})), turn);
    }

    fn search(self: &Arc<Self>, command: &Command, turn: u64) {
        // The answer only says that Chromium listens again.
        self.ask(&Session::Page, command, move |page, _| {
            let step = lock(&page.tools.state).search.answered(turn);
            if let Some(forward) = step {
                page.go_to_result(forward, turn);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_asked_for_during_a_search_are_made_after_it() {
        let mut search = Search::default();
        let turn = search.begin();
        for forward in [true, true, true, false] {
            assert_eq!(search.step(forward), None);
        }
        assert_eq!(search.answered(turn), Some(true));
        assert_eq!(search.answered(turn), Some(true));
        assert_eq!(search.answered(turn), None);
        assert_eq!(search.step(false), Some(turn));
    }

    #[test]
    fn a_step_back_is_made_after_a_search_too() {
        let mut search = Search::default();
        let turn = search.begin();
        search.step(false);
        assert_eq!(search.answered(turn), Some(false));
        assert_eq!(search.answered(turn), None);
    }

    #[test]
    fn new_words_make_one_forget_the_steps_among_the_old_ones() {
        let mut search = Search::default();
        let old = search.begin();
        search.step(true);
        let new = search.begin();
        assert_eq!(search.answered(old), None);
        assert_eq!(search.step(true), None, "the new search is not over");
        assert_eq!(search.answered(new), Some(true));
    }

    #[test]
    fn nothing_follows_a_search_that_was_closed() {
        let mut search = Search::default();
        let turn = search.begin();
        search.step(true);
        search.end();
        assert_eq!(search.answered(turn), None);
    }
}
