//! Elements that ask to be removed after a while.

use super::Ui;
use super::response::Outcome;
use crate::time::{Time, Wake};
use crate::tree::Tree;

/// The time left to an element.
#[derive(Debug)]
struct Countdown {
    left: f64,
    /// Not counting while the pointer or the focus is on the element: someone is reading.
    running_since: Option<Time>,
    done: bool,
}

impl<M: Clone + 'static> Ui<M> {
    /// Sends the messages of the elements whose time has come. Returns when the next one does.
    pub(super) fn count_down(&mut self, previous: &Tree<M>, out: &mut Outcome<M>) -> Wake {
        let mut wake = Wake::Idle;
        for node in &self.tree.nodes {
            let expiry = node
                .handlers
                .as_ref()
                .and_then(|handlers| handlers.expiry.as_ref());
            let Some((millis, message)) = expiry.filter(|_| !node.flags.leaving) else {
                continue;
            };
            let known = self.memory.take::<Countdown>(node.id);
            let mut countdown = known
                .filter(|_| previous.contains(node.id))
                .unwrap_or(Countdown {
                    left: *millis,
                    running_since: None,
                    done: false,
                });
            let hovered = self.interaction.hovered.contains(&node.id);
            let focused = self.interaction.focus.current;
            let focused = focused.is_some_and(|id| self.tree.is_within(id, node.id));
            if let Some(since) = countdown.running_since.take() {
                countdown.left -= self.now.since(since);
            }
            if countdown.left <= 0.0 && !countdown.done {
                countdown.done = true;
                out.messages.push(message.clone());
            }
            if !hovered && !focused && !countdown.done {
                countdown.running_since = Some(self.now);
                wake = wake.or_sooner(Wake::At(self.now + countdown.left));
            }
            self.memory.insert(node.id, countdown);
        }
        wake
    }
}
