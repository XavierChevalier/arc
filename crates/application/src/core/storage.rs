//! Which storage a page uses follows from where its tab is: moving a tab, or giving its space
//! another profile, is enough to have the page load again among the cookies of that profile.

use super::storage_kind;
use crate::ports::engine::StorageKind;
use crate::state::{LivePage, State, WindowKind};
use solstice_domain::time::Timestamp;

#[derive(Debug, Default)]
pub(super) struct StorageWatch {
    /// The sidebar the pages were last compared with. Most events do not change it.
    revision: Option<u64>,
}

impl StorageWatch {
    /// Replaces the pages that are not in the storage of their profile any more. Previews and
    /// pages of mini windows have no place in the sidebar: they stay where they were opened. So
    /// do private pages, whose workspace has a single profile.
    pub(super) fn follow_profiles(&mut self, state: &mut State, now: Timestamp) {
        let revision = Some(state.workspace.revision());
        if std::mem::replace(&mut self.revision, revision) == revision {
            return;
        }
        let pages = state.pages.iter();
        let moved: Vec<_> = pages
            .filter_map(|(tab, page)| {
                let profile = state.workspace.locate(*tab)?.profile;
                let wanted = storage_kind(WindowKind::Main, profile);
                (page.storage != wanted).then_some((*tab, wanted))
            })
            .collect();
        for (tab, storage) in moved {
            if let Some(page) = state.pages.get_mut(&tab) {
                *page = in_storage(page, storage, now);
            }
            // What the previous page asked and showed goes away with it.
            state.prompts.retain(|prompt| prompt.tab != tab);
            state.vault.login_forms.remove(&tab);
        }
    }
}

/// The same page, about to load. What the user chose for the tab stays.
fn in_storage(page: &LivePage, storage: StorageKind, now: Timestamp) -> LivePage {
    let mut fresh = LivePage::new(page.page.tab, page.page.url.clone(), storage, now);
    fresh.page.zoom = page.page.zoom;
    fresh.page.muted = page.page.muted;
    fresh.title.clone_from(&page.title);
    fresh.favicon.clone_from(&page.favicon);
    fresh
}
