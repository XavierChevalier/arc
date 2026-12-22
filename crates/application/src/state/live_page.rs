use crate::features::tabs::Farewell;
use crate::ports::engine::StorageKind;
use solstice_domain::ids::TabId;
use solstice_domain::page::Page;
use solstice_domain::time::Timestamp;

/// A page the engine holds in memory. Adding one to [`State::pages`](super::State::pages) opens
/// it, removing one closes it: the core keeps the engine in step.
#[derive(Clone, Debug, PartialEq)]
pub struct LivePage {
    pub page: Page,
    pub storage: StorageKind,
    pub title: String,
    pub favicon: Option<String>,
    /// Help text of the element under the pointer.
    pub tooltip: Option<String>,
    /// Last time the page was on screen or heard, or refused to leave: tells which ones to unload.
    pub shown_at: Timestamp,
    /// The user asked to close the tab, and the page may still object.
    pub closing: bool,
    /// What becomes of the tab once the engine says that the page is gone.
    pub(crate) farewell: Option<Farewell>,
    /// The address last written in the history, whose title and icon may still come.
    pub(crate) recorded: Option<String>,
    pub(crate) arrival: Arrival,
    /// The user paused what plays, which is thus not over.
    pub(crate) paused: bool,
    /// The user asked for the page on paper, and may look elsewhere before it is ready.
    pub(crate) printing: bool,
}

/// Whether the page showed a document, other than the empty one that every page starts with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Arrival {
    Awaited,
    Done,
}

impl LivePage {
    pub fn new(tab: TabId, url: impl Into<String>, storage: StorageKind, now: Timestamp) -> Self {
        Self {
            page: Page::new(tab, url),
            storage,
            title: String::new(),
            favicon: None,
            tooltip: None,
            shown_at: now,
            closing: false,
            farewell: None,
            recorded: None,
            arrival: Arrival::Awaited,
            paused: false,
            printing: false,
        }
    }

    /// Nothing of a private page may be written down.
    pub const fn is_private(&self) -> bool {
        matches!(self.storage, StorageKind::Ephemeral(_))
    }
}
