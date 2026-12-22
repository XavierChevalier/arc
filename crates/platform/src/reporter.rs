//! How adapters talk to the main loop from any thread.

use crate::invitation::Invitation;
use solstice_application::ports::system::SystemEvent;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};

/// Sends events to the main loop and wakes it up. Clones feed the same loop.
#[derive(Clone)]
pub struct Reporter {
    events: Sender<SystemEvent>,
    wake: Arc<dyn Fn() + Send + Sync>,
    invitation: Invitation,
}

impl std::fmt::Debug for Reporter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Reporter").finish_non_exhaustive()
    }
}

impl Reporter {
    /// `wake` is called after each event, from any thread; it only has to make the main loop
    /// look at the receiver.
    pub fn new(wake: impl Fn() + Send + Sync + 'static) -> (Self, Receiver<SystemEvent>) {
        let (events, receiver) = mpsc::channel();
        let reporter = Self {
            events,
            wake: Arc::new(wake),
            invitation: Invitation::default(),
        };
        (reporter, receiver)
    }

    /// What lets a window come to the front for the last event. It is there before the event.
    pub fn invitation(&self) -> Invitation {
        self.invitation.clone()
    }

    pub fn invite(&self, token: String) {
        self.invitation.leave(token);
    }

    pub(crate) fn report(&self, event: SystemEvent) {
        // Nobody listens any more once the application is quitting.
        if self.events.send(event).is_ok() {
            (self.wake)();
        }
    }
}

#[cfg(test)]
pub(crate) mod testing {
    use std::sync::mpsc::Receiver;
    use std::time::Duration;

    /// Far more than any test needs: only a failure takes that long.
    const LIMIT: Duration = Duration::from_secs(20);

    /// The next message of another thread.
    pub(crate) fn next<T>(messages: &Receiver<T>) -> T {
        messages.recv_timeout(LIMIT).unwrap()
    }

    /// For what cannot be waited for: looks again until it is there.
    #[cfg(target_os = "linux")]
    pub(crate) fn wait_until<T>(mut find: impl FnMut() -> Option<T>) -> T {
        let deadline = std::time::Instant::now() + LIMIT;
        loop {
            if let Some(found) = find() {
                return found;
            }
            assert!(std::time::Instant::now() < deadline, "waited in vain");
            std::thread::yield_now();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn each_event_is_there_before_the_loop_wakes_up() {
        let wakes = Arc::new(AtomicUsize::new(0));
        let counter = Arc::clone(&wakes);
        let (reporter, events) = Reporter::new(move || {
            counter.fetch_add(1, Ordering::SeqCst);
        });
        reporter.report(SystemEvent::MenuChosen("quit".into()));
        assert_eq!(wakes.load(Ordering::SeqCst), 1);
        assert_eq!(
            events.try_recv(),
            Ok(SystemEvent::MenuChosen("quit".into()))
        );
    }

    #[test]
    fn late_events_are_dropped_in_silence() {
        let (reporter, events) = Reporter::new(|| panic!("nobody to wake"));
        drop(events);
        reporter.report(SystemEvent::MenuChosen("quit".into()));
    }
}
