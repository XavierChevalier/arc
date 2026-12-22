use crate::engine::options::Wake;
use crate::locks::lock;
use solstice_application::ports::engine::EngineEvent;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, ThreadId};

/// Facts waiting for the application, from any thread.
#[derive(Debug)]
pub(crate) struct Outbox {
    events: Mutex<Vec<EngineEvent>>,
    wake: Wake,
    owner: ThreadId,
    /// Set while the owner thread is about to collect: waking it again would be useless.
    collecting: AtomicBool,
}

impl Outbox {
    /// Belongs to the current thread, the only one that collects.
    pub(crate) fn new(wake: Wake) -> Self {
        Self {
            events: Mutex::default(),
            wake,
            owner: thread::current().id(),
            collecting: AtomicBool::new(false),
        }
    }

    pub(crate) fn push(&self, event: EngineEvent) {
        lock(&self.events).push(event);
        self.request_collection();
    }

    /// Makes sure the application comes back soon, even if nothing is reported.
    pub(crate) fn request_collection(&self) {
        let expected =
            self.collecting.load(Ordering::Relaxed) && thread::current().id() == self.owner;
        if !expected {
            self.wake.now();
        }
    }

    pub(crate) fn begin_collection(&self) {
        self.collecting.store(true, Ordering::Relaxed);
    }

    pub(crate) fn collect(&self) -> Vec<EngineEvent> {
        self.collecting.store(false, Ordering::Relaxed);
        std::mem::take(&mut lock(&self.events))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use solstice_domain::ids::TabId;
    use std::sync::Arc;
    use std::sync::atomic::AtomicUsize;

    fn outbox() -> (Arc<Outbox>, Arc<AtomicUsize>) {
        let calls = Arc::new(AtomicUsize::new(0));
        let counter = Arc::clone(&calls);
        let wake = Wake::new(move |_| {
            counter.fetch_add(1, Ordering::Relaxed);
        });
        (Arc::new(Outbox::new(wake)), calls)
    }

    const EVENT: EngineEvent = EngineEvent::Crashed { tab: TabId(1) };

    #[test]
    fn events_come_out_once_and_in_order() {
        let (outbox, _) = outbox();
        outbox.push(EVENT);
        outbox.push(EngineEvent::Closed { tab: TabId(1) });
        assert_eq!(
            outbox.collect(),
            [EVENT, EngineEvent::Closed { tab: TabId(1) }]
        );
        assert!(outbox.collect().is_empty());
    }

    #[test]
    fn the_host_is_woken_only_when_it_would_not_look_by_itself() {
        let (outbox, calls) = outbox();
        outbox.push(EVENT);
        assert_eq!(calls.load(Ordering::Relaxed), 1);

        outbox.begin_collection();
        outbox.push(EVENT);
        assert_eq!(calls.load(Ordering::Relaxed), 1);

        let other = Arc::clone(&outbox);
        thread::spawn(move || other.push(EVENT)).join().unwrap();
        assert_eq!(calls.load(Ordering::Relaxed), 2);
    }
}
