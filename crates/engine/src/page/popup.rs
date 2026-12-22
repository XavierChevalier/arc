use super::Page;
use crate::locks::lock;
use solstice_application::ports::engine::StorageKind;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// More than this and a page is opening windows for itself rather than for the user.
const MOST: usize = 8;
const PATIENCE: Duration = Duration::from_secs(10);

/// Pages opened by other pages, alive but not shown until the application gives them a tab.
///
/// Letting Chromium create them keeps `window.opener` working, which sites rely on to sign in.
#[derive(Default)]
pub(crate) struct Popups {
    waiting: Mutex<Vec<Popup>>,
}

struct Popup {
    page: Arc<Page>,
    address: String,
    since: Instant,
}

impl Popups {
    pub(crate) fn has_room(&self) -> bool {
        lock(&self.waiting).len() < MOST
    }

    pub(crate) fn hold(&self, page: Arc<Page>, address: &str, now: Instant) {
        let popup = Popup {
            page,
            address: address.to_owned(),
            since: now,
        };
        lock(&self.waiting).push(popup);
    }

    /// The page already opened for this address and storage, if any.
    pub(crate) fn claim(&self, address: &str, storage: StorageKind) -> Option<Arc<Page>> {
        let mut waiting = lock(&self.waiting);
        let index = waiting
            .iter()
            .position(|popup| popup.address == address && popup.page.storage == storage)?;
        Some(waiting.remove(index).page)
    }

    /// Pages nobody wanted.
    pub(crate) fn expired(&self, now: Instant) -> Vec<Arc<Page>> {
        let mut waiting = lock(&self.waiting);
        let (late, still): (Vec<_>, Vec<_>) = waiting
            .drain(..)
            .partition(|popup| now.saturating_duration_since(popup.since) >= PATIENCE);
        *waiting = still;
        late.into_iter().map(|popup| popup.page).collect()
    }

    pub(crate) fn all(&self) -> Vec<Arc<Page>> {
        lock(&self.waiting)
            .drain(..)
            .map(|popup| popup.page)
            .collect()
    }

    pub(crate) fn storages(&self) -> Vec<StorageKind> {
        lock(&self.waiting)
            .iter()
            .map(|popup| popup.page.storage)
            .collect()
    }
}
