use super::{PageKey, Popups};
use crate::devtools::Names;
use crate::engine::leaflet::Leaflet;
use crate::engine::options::EngineOptions;
use crate::engine::printing::Tray;
use crate::engine::sites::Sites;
use crate::filter::Policy;
use crate::handlers::download::Transfers;
use crate::locks::{lock, read, write};
use crate::mapping::paper::Paper;
use crate::outbox::Outbox;
use crate::questions::Questions;
use solstice_domain::ids::ProfileId;
use solstice_domain::page::Zooms;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, RwLock};

/// What every page needs, from any thread.
pub(crate) struct Shared {
    pub(crate) outbox: Outbox,
    pub(crate) questions: Questions,
    pub(crate) transfers: Transfers,
    pub(crate) popups: Popups,
    pub(crate) names: Names,
    pub(crate) paper: Paper,
    pub(crate) tray: Tray,
    pub(crate) sites: Sites,
    /// Frames to print, waiting for a page of their own.
    pub(crate) leaflets: Mutex<Vec<Leaflet>>,
    policy: RwLock<Arc<Policy>>,
    /// Script that applies the tweaks of the user, if there are any.
    tweaks: Mutex<Option<Arc<str>>>,
    zooms: Mutex<Zooms>,
    pages: AtomicU64,
    documents: AtomicU32,
    /// Someone listens to what pages say to assistive technologies.
    described: AtomicBool,
    /// Pictures per second of the screen pages are shown on.
    frame_rate: AtomicI32,
}

/// Until the screen is known.
const USUAL_FRAME_RATE: i32 = 60;

impl Shared {
    pub(crate) fn new(options: &EngineOptions) -> Arc<Self> {
        Arc::new(Self {
            outbox: Outbox::new(options.wake.clone()),
            questions: Questions::default(),
            transfers: Transfers::new(options.first_download),
            popups: Popups::default(),
            names: Names::random(),
            paper: Paper::for_locale(&options.locale),
            tray: Tray::new(&options.data_directory),
            sites: Sites::new(options.data_directory.clone()),
            leaflets: Mutex::default(),
            policy: RwLock::default(),
            tweaks: Mutex::default(),
            zooms: Mutex::default(),
            pages: AtomicU64::new(0),
            documents: AtomicU32::new(0),
            described: AtomicBool::new(false),
            frame_rate: AtomicI32::new(USUAL_FRAME_RATE),
        })
    }

    pub(crate) fn frame_rate(&self) -> i32 {
        self.frame_rate.load(Ordering::Relaxed)
    }

    /// Returns whether it is another one.
    pub(crate) fn set_frame_rate(&self, per_second: i32) -> bool {
        self.frame_rate.swap(per_second, Ordering::Relaxed) != per_second
    }

    pub(crate) fn next_page(&self) -> PageKey {
        PageKey(self.pages.fetch_add(1, Ordering::Relaxed))
    }

    /// A number for a document described to assistive technologies.
    pub(crate) fn next_document(&self) -> u32 {
        self.documents.fetch_add(1, Ordering::Relaxed)
    }

    pub(crate) fn are_described(&self) -> bool {
        self.described.load(Ordering::Relaxed)
    }

    /// Returns whether it changed.
    pub(crate) fn describe_pages(&self, described: bool) -> bool {
        self.described.swap(described, Ordering::Relaxed) != described
    }

    pub(crate) fn policy(&self) -> Arc<Policy> {
        Arc::clone(&read(&self.policy))
    }

    pub(crate) fn change_policy(&self, change: impl FnOnce(&mut Policy)) {
        let mut policy = Policy::clone(&self.policy());
        change(&mut policy);
        *write(&self.policy) = Arc::new(policy);
    }

    pub(crate) fn tweaks(&self) -> Option<Arc<str>> {
        lock(&self.tweaks).clone()
    }

    pub(crate) fn set_tweaks(&self, script: Option<String>) {
        *lock(&self.tweaks) = script.map(Arc::from);
    }

    /// How large the site of an address is shown.
    pub(crate) fn zoom(&self, profile: ProfileId, address: &str) -> f64 {
        lock(&self.zooms).factor(profile, address)
    }

    pub(crate) fn set_zooms(&self, zooms: Zooms) {
        *lock(&self.zooms) = zooms;
    }
}
