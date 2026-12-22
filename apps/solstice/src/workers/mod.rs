//! Threads that own what is slow, and how they answer.

mod files;
mod history;
#[cfg(test)]
mod tests;
mod vault;

pub(crate) use files::Files;
pub(crate) use history::Records;
pub(crate) use vault::Safe;

use crate::filters::FilterNews;
use crate::pictures::Finding;
use solstice_application::event::StorageEvent;
use std::fmt;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};

#[derive(Debug)]
pub(crate) enum Answer {
    Storage(StorageEvent),
    Picture(Finding),
    Filter(FilterNews),
}

/// Sends answers to the loop, and wakes it up. Clones feed the same loop.
#[derive(Clone)]
pub(crate) struct Answers {
    sender: Sender<Answer>,
    wake: Arc<dyn Fn() + Send + Sync>,
}

impl fmt::Debug for Answers {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Answers").finish_non_exhaustive()
    }
}

impl Answers {
    pub(crate) fn new(wake: Arc<dyn Fn() + Send + Sync>) -> (Self, Receiver<Answer>) {
        let (sender, receiver) = mpsc::channel();
        (Self { sender, wake }, receiver)
    }

    pub(crate) fn send(&self, answer: Answer) {
        // Nobody listens any more once the application is quitting.
        if self.sender.send(answer).is_ok() {
            (self.wake)();
        }
    }

    pub(crate) fn store(&self, event: StorageEvent) {
        self.send(Answer::Storage(event));
    }
}
