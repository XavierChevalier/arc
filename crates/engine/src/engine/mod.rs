//! The engine itself: owns the pages, passes orders on and lets Chromium work.

pub(crate) mod browser;
mod clearing;
pub(crate) mod drag;
mod input;
pub(crate) mod leaflet;
pub(crate) mod options;
mod orders;
pub(crate) mod printing;
pub(crate) mod profile;
pub(crate) mod requests;
pub(crate) mod sink;
pub(crate) mod sites;
pub(crate) mod storage;
mod zooming;

use crate::access::{PageDescription, Telling};
use crate::filter::RequestFilter;
use crate::locks::lock;
use crate::page::{Life, Page, Role, Shared};
#[cfg(target_os = "linux")]
use crate::process::Desktop;
use crate::process::{self, StartError};
use accesskit::{ActionRequest, NodeId};
use cef::ImplBrowserHost;
use clearing::Clearing;
use options::EngineOptions;
use solstice_application::ports::engine::{
    Cursor, EngineEvent, EngineRequest, FrameSink, PageInput, StorageKind, WebEngine,
};
use solstice_domain::geometry::Rect;
use solstice_domain::ids::TabId;
use std::collections::HashMap;
use std::fmt;
use std::marker::PhantomData;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use storage::Storages;

/// Chromium starts once in the life of a process.
static STARTED: AtomicBool = AtomicBool::new(false);

/// How long pages may take to close when the engine stops.
const FAREWELL: Duration = Duration::from_secs(10);
const BREATH: Duration = Duration::from_millis(2);

/// Chromium, showing pages as pictures. Lives on the thread that started it.
pub struct CefEngine {
    shared: Arc<Shared>,
    pages: HashMap<TabId, Arc<Page>>,
    /// Pages without a tab: those finishing a download or an errand.
    others: Vec<Arc<Page>>,
    opening: Vec<Opening>,
    storages: Storages,
    #[cfg(target_os = "linux")]
    desktop: Desktop,
    /// Keeps the engine on its thread: Chromium does not accept calls from another one.
    here: PhantomData<*const ()>,
}

/// A page waiting for its storage.
struct Opening {
    page: Arc<Page>,
    task: Task,
}

enum Task {
    Show(String),
    Clear(Clearing),
}

impl fmt::Debug for CefEngine {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CefEngine")
            .field("tabs", &self.pages.keys())
            .finish_non_exhaustive()
    }
}

impl CefEngine {
    /// Starts Chromium. [`run_subprocess_if_needed`](crate::run_subprocess_if_needed) must have
    /// been called before.
    ///
    /// # Errors
    /// When Chromium was already started, cannot find its files, or when the data directory is
    /// used by another instance.
    pub fn start(options: &EngineOptions) -> Result<Self, StartError> {
        if STARTED.swap(true, Ordering::Relaxed) {
            return Err(StartError::AlreadyStarted);
        }
        process::initialize(options)?;
        Ok(Self {
            shared: Shared::new(options),
            pages: HashMap::new(),
            others: Vec::new(),
            opening: Vec::new(),
            storages: Storages::new(options.data_directory.clone()),
            #[cfg(target_os = "linux")]
            desktop: Desktop::new(options.wake.clone()),
            here: PhantomData,
        })
    }

    /// Filters the requests of every page from now on, when the user's policy asks for it.
    /// Compile the lists on another thread: it takes a while.
    pub fn set_request_filter(&mut self, filter: Option<Arc<dyn RequestFilter>>) {
        self.shared.change_policy(|policy| policy.filter = filter);
    }

    /// Whether pages say what they show, for people who use assistive technologies. It costs
    /// Chromium a lot: only while someone listens.
    pub fn describe_pages(&mut self, wanted: bool) {
        if self.shared.describe_pages(wanted) {
            for page in self.everyone() {
                page.describe(wanted);
                page.follow_scrolls();
            }
        }
    }

    /// What a page says to assistive technologies. `None` when it has nothing to say, or nothing
    /// new.
    pub fn page_description(&mut self, tab: TabId, telling: Telling) -> Option<PageDescription> {
        let page = self.pages.get(&tab)?;
        let scale = f64::from(lock(&page.view).scale);
        lock(&page.access).tell(telling, scale)
    }

    /// Whether [`Self::page_description`] has something to say.
    pub fn has_news(&self, tab: TabId) -> bool {
        let page = self.pages.get(&tab);
        page.is_some_and(|page| lock(&page.access).has_news())
    }

    /// Whether a page was told to have this node.
    pub fn is_in_page(&self, tab: TabId, node: NodeId) -> bool {
        let page = self.pages.get(&tab);
        page.is_some_and(|page| lock(&page.access).knows(node))
    }

    /// Does to a node of a page what an assistive technology asks.
    pub fn act_on_page(&mut self, tab: TabId, request: &ActionRequest) {
        if let Some(page) = self.pages.get(&tab) {
            page.act_on(request);
        }
    }

    /// Pages paint at most this many pictures per second: those of the screen they are shown on.
    pub fn paint_at(&mut self, per_second: u32) {
        let rate = i32::try_from(per_second).unwrap_or(i32::MAX).max(1);
        if !self.shared.set_frame_rate(rate) {
            return;
        }
        for host in self.everyone().iter().filter_map(|page| page.host()) {
            host.set_windowless_frame_rate(rate);
        }
    }

    fn work(&mut self) {
        for page in self.everyone() {
            page.repaint_if_missed();
            page.refresh_color_scheme();
        }
        self.turn();
        self.open_leaflets();
        self.open_ready_pages();
        let now = Instant::now();
        for page in self.everyone() {
            page.advance_drag(now);
            page.release_console();
            page.report_missing_icon(now);
            page.report_zoom();
        }
        for page in self.shared.popups.expired(now) {
            page.close_now();
            self.others.push(page);
        }
        self.forget_closed_pages();
    }

    /// Lets Chromium, and what it hears from the desktop, do the work that is due.
    #[cfg_attr(
        not(target_os = "linux"),
        expect(
            clippy::unused_self,
            reason = "the desktop speaks to the application itself"
        )
    )]
    fn turn(&self) {
        cef::do_message_loop_work();
        #[cfg(target_os = "linux")]
        self.desktop.listen();
    }

    fn everyone(&self) -> Vec<Arc<Page>> {
        self.pages.values().chain(&self.others).cloned().collect()
    }

    fn open_ready_pages(&mut self) {
        for opening in std::mem::take(&mut self.opening) {
            if opening.page.life() == Life::Closed {
                continue;
            }
            let Some(mut context) = self.storages.get(opening.page.storage, &self.shared) else {
                self.opening.push(opening);
                continue;
            };
            let page = opening.page;
            match opening.task {
                Task::Show(address) => {
                    browser::create(&page, &mut context, &address);
                }
                Task::Clear(clearing) => {
                    clearing.start(&context);
                    if browser::create(&page, &mut context, "about:blank") {
                        let sites = self.shared.sites.take(page.storage, clearing.origin());
                        self.note_open_sites(page.storage);
                        clearing.finish(&page, sites);
                    }
                }
            }
        }
    }

    /// Documents that are still there can keep something again.
    fn note_open_sites(&self, storage: StorageKind) {
        for page in self.everyone().iter().filter(|it| it.storage == storage) {
            for key in page.tools.storage_keys() {
                self.shared.sites.note(storage, &key);
            }
        }
    }

    fn forget_closed_pages(&mut self) {
        for page in self.everyone() {
            let done = page.life() == Life::Lingering && !self.shared.transfers.uses(page.key);
            if done {
                page.close_now();
            }
        }
        let count = self.pages.len();
        for page in self
            .pages
            .values()
            .filter(|page| page.life() == Life::Lingering)
        {
            self.others.push(Arc::clone(page));
        }
        let gone = |page: &Arc<Page>| matches!(page.life(), Life::Closed | Life::Lingering);
        self.pages.retain(|_, page| !gone(page));
        self.others.retain(|page| page.life() != Life::Closed);
        if self.pages.len() != count {
            self.close_orphan_inspectors();
        }
        let used: Vec<StorageKind> = self
            .everyone()
            .iter()
            .map(|page| page.storage)
            .chain(self.shared.popups.storages())
            .collect();
        self.storages.keep(&used);
        self.shared.sites.keep(&used);
    }

    /// Developer tools have nothing to show once the page is gone.
    fn close_orphan_inspectors(&self) {
        let orphan = |page: &&Arc<Page>| {
            let present = |subject: &Arc<Page>| subject.tab().is_some();
            page.role == Role::DevTools && !page.subject().as_ref().is_some_and(present)
        };
        for page in self.pages.values().filter(orphan) {
            page.close_now();
        }
    }

    fn shut_down(&mut self) {
        let mut pages = self.everyone();
        pages.extend(self.shared.popups.all());
        self.opening.clear();
        for page in &pages {
            page.close_now();
        }
        let deadline = Instant::now() + FAREWELL;
        let closed = |page: &Arc<Page>| page.browser().is_none();
        while !pages.iter().all(closed) && Instant::now() < deadline {
            self.turn();
            // The host no longer waits for us, so nothing tells when Chromium has work to do.
            std::thread::park_timeout(BREATH);
        }
        for page in pages.iter().filter(|page| !closed(page)) {
            tracing::warn!("a page did not close in time");
            page.closed();
        }
        self.pages.clear();
        self.others.clear();
        self.storages.close();
        drop(pages);
        cef::shutdown();
        self.storages.sweep();
    }
}

impl WebEngine for CefEngine {
    fn request(&mut self, request: EngineRequest) {
        self.order(request);
    }

    fn input(&mut self, tab: TabId, input: PageInput) {
        if let Some(page) = self.pages.get(&tab) {
            page.input(input);
        }
    }

    fn cursor(&self, tab: TabId) -> Cursor {
        self.pages
            .get(&tab)
            .map_or(Cursor::Default, |page| lock(&page.view).cursor)
    }

    fn composition_area(&self, tab: TabId) -> Option<Rect> {
        lock(&self.pages.get(&tab)?.view).composition
    }

    fn pump(&mut self, frames: &mut dyn FrameSink) -> Vec<EngineEvent> {
        self.shared.outbox.begin_collection();
        sink::during(frames, || self.work());
        self.shared.outbox.collect()
    }
}

impl Drop for CefEngine {
    fn drop(&mut self) {
        self.shut_down();
    }
}
