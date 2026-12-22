//! A live page: what we know about it, shared between Chromium's callbacks and the engine.

mod debut;
mod popup;
mod shared;
mod threshold;
mod turning;
mod view;
mod visit;

pub(crate) use debut::{Debut, EMPTY};
pub(crate) use popup::Popups;
pub(crate) use shared::Shared;
pub(crate) use view::View;
pub(crate) use visit::Visit;

use self::threshold::Threshold;
use crate::access::Access;
use crate::devtools::{DevTools, FRONT_END_ORIGIN, Worlds};
use crate::engine::drag::Drag;
use crate::engine::leaflet::Leaflet;
use crate::engine::printing::Paperwork;
use crate::filter::Attribution;
use crate::locks::lock;
use cef::{Browser, BrowserHost, Frame, ImplBrowser};
use solstice_application::ports::engine::{EngineEvent, EngineRequest, StorageKind};
use solstice_domain::ids::TabId;
use std::sync::{Arc, Mutex, OnceLock};

/// Identifies a page inside this crate, even one that is not a tab yet.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct PageKey(pub(crate) u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Role {
    /// Shows a site.
    Content,
    /// Shows the developer tools of another page. Our scripts have nothing to do there.
    DevTools,
    /// Never shown: gives access to the storage of a profile.
    Errand,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Life {
    /// Chromium is still creating the browser, or preparing it for its first document.
    Opening,
    Open,
    /// The page was asked whether it agrees to close.
    Closing,
    /// Gone for the application, alive until its downloads or its errand are finished.
    Lingering,
    Closed,
}

type Fact = Box<dyn FnOnce(TabId) -> EngineEvent + Send>;

/// Who hears about this page.
enum Audience {
    Tab(TabId),
    /// A page opened by another one: what happens is kept until the application gives it a tab.
    Unclaimed(Vec<Fact>),
    Nobody,
}

pub(crate) struct Page {
    pub(crate) key: PageKey,
    pub(crate) role: Role,
    pub(crate) storage: StorageKind,
    pub(crate) shared: Arc<Shared>,
    pub(crate) view: Mutex<View>,
    pub(crate) visit: Mutex<Visit>,
    pub(crate) requests: Mutex<Attribution>,
    pub(crate) drag: Mutex<Option<Drag>>,
    pub(crate) tools: DevTools,
    pub(crate) access: Mutex<Access>,
    pub(crate) debut: Mutex<Debut>,
    pub(crate) threshold: Threshold,
    pub(crate) paperwork: Mutex<Paperwork>,
    /// What this page was created to put on paper.
    pub(crate) leaflet: OnceLock<Leaflet>,
    /// Requests received before the page could carry them out.
    pub(crate) waiting: Mutex<Vec<EngineRequest>>,
    audience: Mutex<Audience>,
    browser: Mutex<Option<Browser>>,
    life: Mutex<Life>,
}

impl Page {
    pub(crate) fn new(
        shared: &Arc<Shared>,
        role: Role,
        storage: StorageKind,
        tab: Option<TabId>,
    ) -> Arc<Self> {
        let audience = match (tab, role) {
            (Some(tab), _) => Audience::Tab(tab),
            (None, Role::Errand) => Audience::Nobody,
            (None, _) => Audience::Unclaimed(Vec::new()),
        };
        Arc::new(Self {
            key: shared.next_page(),
            role,
            storage,
            shared: Arc::clone(shared),
            view: Mutex::new(View {
                // The application only shows and hides pages of its own.
                visible: role == Role::Errand,
                ..View::default()
            }),
            visit: Mutex::default(),
            requests: Mutex::default(),
            drag: Mutex::default(),
            tools: DevTools::new(match role {
                Role::DevTools => Worlds::of_origin(FRONT_END_ORIGIN),
                Role::Content | Role::Errand => Worlds::new(&shared.names.world),
            }),
            access: Mutex::default(),
            debut: Mutex::default(),
            threshold: Threshold::default(),
            paperwork: Mutex::default(),
            leaflet: OnceLock::new(),
            waiting: Mutex::default(),
            audience: Mutex::new(audience),
            browser: Mutex::default(),
            life: Mutex::new(Life::Opening),
        })
    }

    pub(crate) fn tab(&self) -> Option<TabId> {
        match &*lock(&self.audience) {
            Audience::Tab(tab) => Some(*tab),
            Audience::Unclaimed(_) | Audience::Nobody => None,
        }
    }

    /// Reports a fact about this page, now or when it becomes a tab.
    pub(crate) fn report(&self, fact: impl FnOnce(TabId) -> EngineEvent + Send + 'static) {
        if self.is_getting_ready() {
            return;
        }
        let mut audience = lock(&self.audience);
        match &mut *audience {
            Audience::Tab(tab) => {
                let event = fact(*tab);
                drop(audience);
                self.shared.outbox.push(event);
            }
            Audience::Unclaimed(facts) => facts.push(Box::new(fact)),
            Audience::Nobody => {}
        }
    }

    /// The application gave this page a tab: it learns everything that happened so far.
    pub(crate) fn claim(&self, tab: TabId) {
        // It looked like its opener so far. Every tab starts light: the application says so when
        // this one does not.
        lock(&self.view).dark = false;
        let before = std::mem::replace(&mut *lock(&self.audience), Audience::Tab(tab));
        if let Audience::Unclaimed(facts) = before {
            for fact in facts {
                self.shared.outbox.push(fact(tab));
            }
        }
    }

    /// Nothing more is reported, except that the page is gone.
    pub(crate) fn mute_reports(&self) {
        *lock(&self.debut) = Debut::Over;
        self.report(|tab| EngineEvent::Closed { tab });
        *lock(&self.audience) = Audience::Nobody;
    }

    /// Whether another page opened this one and it has no tab yet.
    pub(crate) fn is_popup(&self) -> bool {
        matches!(*lock(&self.audience), Audience::Unclaimed(_))
    }

    pub(crate) fn browser(&self) -> Option<Browser> {
        lock(&self.browser).clone()
    }

    pub(crate) fn host(&self) -> Option<BrowserHost> {
        self.browser()?.host()
    }

    pub(crate) fn main_frame(&self) -> Option<Frame> {
        self.browser()?.main_frame()
    }

    pub(crate) fn life(&self) -> Life {
        *lock(&self.life)
    }

    pub(crate) fn set_life(&self, life: Life) {
        *lock(&self.life) = life;
    }

    pub(crate) fn opened(&self, browser: Browser) {
        *lock(&self.browser) = Some(browser);
        // The pages we create still have to get ready.
        if self.role == Role::Errand || self.tab().is_none() {
            self.set_life(Life::Open);
        }
    }

    /// Lets go of everything that belongs to Chromium, which could not close otherwise.
    pub(crate) fn closed(self: &Arc<Self>) {
        self.shared.questions.withdraw(self.key, |_| true);
        self.stop_inspecting();
        self.tools.disconnect();
        let released = (lock(&self.drag).take(), lock(&self.browser).take());
        drop(released);
        for event in self.shared.transfers.withdraw(self.key) {
            self.shared.outbox.push(event);
        }
        self.set_life(Life::Closed);
        self.delivers_leaflet();
        self.mute_reports();
    }
}
