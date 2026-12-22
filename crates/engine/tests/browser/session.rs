//! Drives the engine the way the application does, and waits for facts instead of time.

use crate::pictures::Pictures;
use crate::server::{Response, Server};
use solstice_application::ports::engine::{
    CaptureArea, EngineEvent, EngineRequest, PageInput, StorageKind, WebEngine,
};
use solstice_domain::geometry::Size;
use solstice_domain::ids::{ProfileId, TabId};
use solstice_domain::page::Zooms;
use solstice_engine::{CefEngine, EngineOptions, Wake};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

/// Long enough for a busy machine; a check that works takes a fraction of a second.
const PATIENCE: Duration = Duration::from_secs(20);
/// For facts that must not happen: the engine has this long to be wrong.
const CAUTION: Duration = Duration::from_millis(400);
/// Chromium expects to be called about thirty times per second.
const TICK: Duration = Duration::from_millis(33);

pub(crate) const STORAGE: StorageKind = StorageKind::Persistent(ProfileId(1));
pub(crate) const SIZE: Size = Size::new(800.0, 600.0);

/// Says when the first contents are on screen, and makes sure that there are some.
const SOMETHING_TO_SEE: &str = "<span style='position:fixed;right:0;bottom:0'>.</span><script>
    new PerformanceObserver(list => {
        if (list.getEntriesByName('first-contentful-paint').length)
            fetch(`/painted?${location.pathname}`);
    }).observe({ type: 'paint', buffered: true });</script>";

/// Start of the message of a check that could not be made here.
pub(crate) const SKIPPED: &str = "skipped";

pub(crate) type Outcome = Result<(), String>;

/// Chromium refuses permissions without asking when no screen exists.
pub(crate) fn needs_display() -> Outcome {
    if crate::has_display() {
        return Ok(());
    }
    Err(format!("{SKIPPED}: needs a display server"))
}

macro_rules! ensure {
    ($condition:expr, $($message:tt)+) => {
        if !$condition {
            return Err(format!($($message)+));
        }
    };
}
pub(crate) use ensure;

fn has_loaded(event: &EngineEvent, tab: TabId) -> bool {
    matches!(event, EngineEvent::LoadingChanged { tab: t, loading: false, .. } if *t == tab)
}

pub(crate) fn title_of(event: &EngineEvent, tab: TabId) -> Option<String> {
    match event {
        EngineEvent::TitleChanged { tab: t, title } if *t == tab => Some(title.clone()),
        _ => None,
    }
}

pub(crate) struct Session {
    pub(crate) engine: CefEngine,
    pub(crate) server: Server,
    pub(crate) directory: PathBuf,
    pub(crate) events: Vec<EngineEvent>,
    pub(crate) pictures: Pictures,
    wakes: Receiver<Instant>,
    tabs: u64,
    open: Vec<TabId>,
}

impl Session {
    pub(crate) fn start(
        directory: &Path,
        configure: impl FnOnce(EngineOptions) -> EngineOptions,
    ) -> Result<Self, String> {
        let (sender, wakes) = mpsc::channel();
        let wake = Wake::new(move |delay| {
            let _ = sender.send(Instant::now() + delay);
        });
        let options = configure(EngineOptions::new(directory.join("engine"), wake));
        let engine = CefEngine::start(&options).map_err(|error| error.to_string())?;
        let server = Server::start().map_err(|error| error.to_string())?;
        Ok(Self {
            engine,
            server,
            directory: directory.to_owned(),
            events: Vec::new(),
            pictures: Pictures::default(),
            wakes,
            tabs: 0,
            open: Vec::new(),
        })
    }

    pub(crate) fn new_tab(&mut self) -> TabId {
        self.tabs += 1;
        let tab = TabId(self.tabs);
        self.open.push(tab);
        tab
    }

    /// Opens an address in a new tab of the usual size.
    pub(crate) fn open(&mut self, url: &str) -> TabId {
        self.open_in(url, STORAGE)
    }

    pub(crate) fn open_in(&mut self, url: &str, storage: StorageKind) -> TabId {
        let tab = self.open_hidden(url, storage);
        self.engine
            .request(EngineRequest::SetVisible { tab, visible: true });
        tab
    }

    /// Opens a page like a tab in the background.
    pub(crate) fn open_hidden(&mut self, url: &str, storage: StorageKind) -> TabId {
        let tab = self.new_tab();
        self.engine.request(EngineRequest::Open {
            tab,
            url: url.into(),
            storage,
        });
        self.engine.request(EngineRequest::Resize {
            tab,
            size: SIZE,
            scale: 1.0,
        });
        self.engine
            .request(EngineRequest::Focus { tab, focused: true });
        tab
    }

    /// Publishes a page that says when it is on screen.
    pub(crate) fn prepare(&mut self, path: &str, html: &str) -> String {
        // An earlier page may have said so from the same address.
        self.server.forget_requests("/painted", path);
        self.server.page(path, &format!("{html}{SOMETHING_TO_SEE}"))
    }

    /// Opens a page made of `html` and waits until it is loaded and on screen: Chromium ignores
    /// what the user does before that.
    pub(crate) fn show(&mut self, path: &str, html: &str) -> Result<TabId, String> {
        let url = self.prepare(path, html);
        self.show_address(&url, path)
    }

    /// Like [`Self::show`], for a page published by [`Self::prepare`].
    pub(crate) fn show_address(&mut self, url: &str, path: &str) -> Result<TabId, String> {
        let tab = self.open(url);
        self.on_screen(tab, path)?;
        Ok(tab)
    }

    /// Waits for a page published by [`Self::prepare`] to be loaded and on screen.
    pub(crate) fn on_screen(&mut self, tab: TabId, path: &str) -> Outcome {
        // What the page did meanwhile stays available to the check.
        self.wait("the page to be loaded", |session| {
            let index = session
                .events
                .iter()
                .position(|event| has_loaded(event, tab))?;
            session.events.remove(index);
            Some(())
        })?;
        self.wait("the page to be on screen", |session| {
            let painted = session.server.requests("/painted");
            painted
                .iter()
                .any(|request| request.query == path)
                .then_some(())
        })
    }

    /// Waits until the page did what it was asked so far, which leaves no trace of its own.
    pub(crate) fn obeyed(&mut self, tab: TabId) -> Outcome {
        let area = CaptureArea::Viewport;
        self.request(EngineRequest::Capture { tab, area });
        self.wait("the page to obey", |session| {
            let is_answer = |event: &EngineEvent| matches!(event, EngineEvent::Captured { tab: t, .. } if *t == tab);
            let index = session.events.iter().position(is_answer)?;
            session.events.remove(index);
            Some(())
        })
    }

    /// Opens a page without waiting: it is going to block on a question.
    pub(crate) fn show_at_once(&mut self, path: &str, html: &str) -> TabId {
        let url = self.server.page(path, html);
        self.open(&url)
    }

    pub(crate) fn publish(&mut self, path: &str, response: Response) -> String {
        self.server.publish(path, response)
    }

    pub(crate) fn request(&mut self, request: EngineRequest) {
        self.engine.request(request);
    }

    fn turn(&mut self) {
        let events = self.engine.pump(&mut self.pictures);
        self.events.extend(events);
    }

    /// Sleeps until Chromium has something to do, like the event loop of the application.
    fn rest(&mut self) {
        let mut due = Instant::now() + TICK;
        while let Some(left) = due.checked_duration_since(Instant::now()) {
            match self.wakes.recv_timeout(left) {
                Ok(wanted) => due = due.min(wanted),
                Err(_) => break,
            }
        }
    }

    pub(crate) fn wait<T>(
        &mut self,
        what: &str,
        mut find: impl FnMut(&mut Self) -> Option<T>,
    ) -> Result<T, String> {
        let deadline = Instant::now() + PATIENCE;
        loop {
            if let Some(found) = find(self) {
                return Ok(found);
            }
            if Instant::now() > deadline {
                let seen: Vec<String> = self
                    .events
                    .iter()
                    .rev()
                    .take(12)
                    .map(|event| format!("{event:.0?}"))
                    .collect();
                let seen = seen.join("\n      ");
                return Err(format!(
                    "waited in vain for {what}; last events:\n      {seen}"
                ));
            }
            self.rest();
            self.turn();
        }
    }

    /// Waits for an event, and forgets it with those before it.
    pub(crate) fn event<T>(
        &mut self,
        what: &str,
        find: impl Fn(&EngineEvent) -> Option<T>,
    ) -> Result<T, String> {
        self.wait(what, |session| {
            let (index, found) = session
                .events
                .iter()
                .enumerate()
                .find_map(|(index, event)| Some((index, find(event)?)))?;
            session.events.drain(..=index);
            Some(found)
        })
    }

    /// Checks that something does not happen while the engine is given time to do it.
    pub(crate) fn never<T>(
        &mut self,
        what: &str,
        find: impl Fn(&EngineEvent) -> Option<T>,
    ) -> Outcome {
        let end = Instant::now() + CAUTION;
        while Instant::now() < end {
            self.rest();
            self.turn();
        }
        ensure!(
            !self.events.iter().any(|event| find(event).is_some()),
            "{what} happened"
        );
        Ok(())
    }

    pub(crate) fn loaded(&mut self, tab: TabId) -> Outcome {
        self.event("the end of loading", |event| {
            has_loaded(event, tab).then_some(())
        })
    }

    /// Pages under test speak through their title. The event stays available.
    pub(crate) fn title(&mut self, tab: TabId, expected: &str) -> Outcome {
        self.wait(&format!("the title {expected:?}"), |session| {
            let mut titles = session
                .events
                .iter()
                .filter_map(|event| title_of(event, tab));
            titles.any(|title| title == expected).then_some(())
        })
    }

    /// Waits for a title that starts with `prefix` and gives the rest.
    pub(crate) fn report(&mut self, tab: TabId, prefix: &str) -> Result<String, String> {
        self.event(&format!("a title starting with {prefix:?}"), |event| {
            title_of(event, tab)?
                .strip_prefix(prefix)
                .map(str::to_owned)
        })
    }

    pub(crate) fn input(&mut self, tab: TabId, input: PageInput) {
        self.engine.input(tab, input);
    }

    /// Asks every page to close, and tells which ones there were.
    pub(crate) fn leave_all(&mut self) -> Vec<TabId> {
        let tabs = std::mem::take(&mut self.open);
        for tab in tabs.iter().copied() {
            // The second time is not refused by pages with unsaved changes.
            self.request(EngineRequest::Close { tab });
            self.request(EngineRequest::Close { tab });
        }
        tabs
    }

    /// Closes what a check left open, so that the next one starts from nothing.
    pub(crate) fn tidy(&mut self) {
        self.leave_all();
        for _ in 0..2 {
            self.turn();
        }
        self.events.clear();
        self.pictures.0.clear();
        self.engine.describe_pages(false);
        self.request(EngineRequest::SetZooms(Zooms::default()));
    }
}
