//! Fetches made by the browser itself: feeds, suggestions, icons, filter lists.

mod client;
mod network;
mod resolver;
mod target;
mod way;

use crate::reporter::Reporter;
use client::Client;
use solstice_application::ports::system::{
    AskId, FetchError, FetchRequest, Fetched, Fetcher, SystemEvent,
};
use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;
#[cfg(target_os = "linux")]
pub(crate) use way::Ways;

/// Enough for a few slow servers not to hold back the others.
const MAX_WORKERS: usize = 8;

/// Runs each fetch on one of a few threads, started when needed.
#[derive(Debug)]
pub struct WebFetcher {
    shared: Arc<Shared>,
}

#[derive(Debug)]
struct Shared {
    client: Client,
    reporter: Reporter,
    state: Mutex<State>,
    /// Signals a new job, or the end.
    changed: Condvar,
}

#[derive(Debug, Default)]
struct State {
    waiting: VecDeque<Job>,
    /// The fetches not answered yet. Whoever removes one answers it, hence exactly one answer.
    pending: HashMap<AskId, Ticket>,
    last_ticket: Ticket,
    workers: usize,
    idle: usize,
    closed: bool,
}

/// Tells apart two fetches that used the same id one after the other.
type Ticket = u64;

#[derive(Debug)]
struct Job {
    ask: AskId,
    ticket: Ticket,
    request: FetchRequest,
}

impl WebFetcher {
    pub fn new(reporter: Reporter) -> Self {
        #[cfg(target_os = "linux")]
        let ways = crate::linux::DesktopProxies::default();
        #[cfg(not(target_os = "linux"))]
        let ways = way::NoWays;
        Self {
            shared: Arc::new(Shared {
                client: Client::new(Box::new(ways)),
                reporter,
                state: Mutex::default(),
                changed: Condvar::new(),
            }),
        }
    }

    fn start_worker(&self) {
        let shared = Arc::clone(&self.shared);
        let started = thread::Builder::new()
            .name("fetch".into())
            .spawn(move || shared.work());
        if let Err(error) = started {
            // With another worker alive the job only waits longer.
            tracing::warn!(%error, "cannot start a thread");
            self.shared.lock().workers -= 1;
        }
    }
}

impl Fetcher for WebFetcher {
    fn fetch(&mut self, ask: AskId, request: FetchRequest) {
        self.cancel(ask);
        let mut state = self.shared.lock();
        state.last_ticket += 1;
        let ticket = state.last_ticket;
        state.pending.insert(ask, ticket);
        state.waiting.push_back(Job {
            ask,
            ticket,
            request,
        });
        let needed = state.waiting.len() > state.idle && state.workers < MAX_WORKERS;
        state.workers += usize::from(needed);
        drop(state);
        self.shared.changed.notify_one();
        if needed {
            self.start_worker();
        }
    }

    fn cancel(&mut self, ask: AskId) {
        let cancelled = self.shared.lock().pending.remove(&ask).is_some();
        if cancelled {
            self.shared.answer(ask, Err(FetchError::Cancelled));
        }
    }
}

impl Drop for WebFetcher {
    fn drop(&mut self) {
        let mut state = self.shared.lock();
        state.closed = true;
        state.pending.clear();
        state.waiting.clear();
        drop(state);
        // Workers in the middle of an exchange are not waited for: a server may be slow.
        self.shared.changed.notify_all();
    }
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn work(&self) {
        while let Some(job) = self.next_job() {
            let limits = job.request.purpose.into();
            let cancelled = || self.lock().pending.get(&job.ask) != Some(&job.ticket);
            let result = self.client.exchange(&job.request, limits, &cancelled);
            let mut state = self.lock();
            if state.pending.get(&job.ask) == Some(&job.ticket) {
                state.pending.remove(&job.ask);
                drop(state);
                self.answer(job.ask, result);
            }
        }
    }

    fn next_job(&self) -> Option<Job> {
        let mut state = self.lock();
        loop {
            if state.closed {
                return None;
            }
            if let Some(job) = state.waiting.pop_front() {
                return Some(job);
            }
            state.idle += 1;
            state = self
                .changed
                .wait(state)
                .unwrap_or_else(PoisonError::into_inner);
            state.idle -= 1;
        }
    }

    fn answer(&self, ask: AskId, result: Result<Fetched, FetchError>) {
        self.reporter.report(SystemEvent::Fetched { ask, result });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use solstice_application::ports::system::FetchPurpose;
    use solstice_testkit::web_server::{Gate, Response, Site, WebServer};
    use std::sync::mpsc::Receiver;

    fn fetcher() -> (WebFetcher, Receiver<SystemEvent>) {
        let (reporter, events) = Reporter::new(|| {});
        (WebFetcher::new(reporter), events)
    }

    fn feed(url: String) -> FetchRequest {
        FetchRequest {
            url,
            purpose: FetchPurpose::Feed,
            from_page: None,
        }
    }

    fn next(events: &Receiver<SystemEvent>) -> (AskId, Result<String, FetchError>) {
        match crate::reporter::testing::next(events) {
            SystemEvent::Fetched { ask, result } => {
                (ask, result.map(|f| String::from_utf8(f.bytes).unwrap()))
            }
            other => panic!("unexpected event: {other:?}"),
        }
    }

    #[test]
    fn many_fetches_are_all_answered() {
        let site = Site::new().route("/", |request| Response::text(request.query.clone()));
        let server = WebServer::start(site).unwrap();
        let (mut fetcher, events) = fetcher();
        for id in 0..30 {
            fetcher.fetch(AskId(id), feed(server.url(&format!("/?{id}"))));
        }
        let mut answers: Vec<_> = (0..30).map(|_| next(&events)).collect();
        answers.sort_by_key(|(ask, _)| *ask);
        for (id, (ask, result)) in answers.into_iter().enumerate() {
            assert_eq!(ask, AskId(id as u64));
            assert_eq!(result, Ok(id.to_string()));
        }
    }

    #[test]
    fn a_cancelled_fetch_is_answered_at_once_and_once_only() {
        let gate = Gate::default();
        let site = Site::new()
            .fixed("/slow", Response::text("late").held(0, &gate))
            .fixed("/quick", Response::text("quick"));
        let server = WebServer::start(site).unwrap();
        let (mut fetcher, events) = fetcher();
        fetcher.fetch(AskId(1), feed(server.url("/slow")));
        fetcher.cancel(AskId(1));
        assert_eq!(next(&events), (AskId(1), Err(FetchError::Cancelled)));

        gate.open();
        fetcher.fetch(AskId(2), feed(server.url("/quick")));
        assert_eq!(next(&events), (AskId(2), Ok("quick".into())));
        assert!(events.try_recv().is_err());
    }

    #[test]
    fn using_an_id_again_replaces_the_fetch() {
        let site = Site::new()
            .fixed("/slow", Response::text("old").held(0, &Gate::default()))
            .fixed("/quick", Response::text("new"));
        let server = WebServer::start(site).unwrap();
        let (mut fetcher, events) = fetcher();
        fetcher.fetch(AskId(1), feed(server.url("/slow")));
        fetcher.fetch(AskId(1), feed(server.url("/quick")));
        assert_eq!(next(&events), (AskId(1), Err(FetchError::Cancelled)));
        assert_eq!(next(&events), (AskId(1), Ok("new".into())));
    }

    #[test]
    fn cancelling_what_is_over_does_nothing() {
        let (mut fetcher, events) = fetcher();
        fetcher.cancel(AskId(7));
        assert!(events.try_recv().is_err());
    }
}
