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
    /// Last time the page was on screen: tells which ones to unload.
    pub shown_at: Timestamp,
    /// The user asked to close the tab, and the page may still object.
    pub closing: bool,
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
        }
    }

    /// Nothing of a private page may be written down.
    pub const fn is_private(&self) -> bool {
        matches!(self.storage, StorageKind::Ephemeral(_))
    }
}
