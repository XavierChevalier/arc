//! Keeping a folder in step with its feed.

use super::{Destination, Tab, Workspace, WorkspaceError};
use crate::feeds::FeedEntry;
use crate::ids::{FolderId, IdSequence, ItemId, TabId};
use crate::time::Timestamp;
use std::collections::BTreeSet;

/// What a refresh changed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FeedSync {
    pub added: Vec<TabId>,
    pub removed: Vec<TabId>,
}

impl Workspace {
    /// Applies the current content of a feed to its folder.
    ///
    /// New entries go on top, in the order of the feed. Entries that left the feed go away, unless
    /// the user opened, renamed or moved them. An entry the user removed does not come back for as
    /// long as the feed lists it, and tabs the user added are never touched.
    pub fn sync_live_folder(
        &mut self,
        ids: &mut IdSequence,
        id: FolderId,
        entries: &[FeedEntry],
        now: Timestamp,
    ) -> Result<FeedSync, WorkspaceError> {
        let folder = self.require_folder(id)?;
        if folder.feed.is_none() {
            return Err(WorkspaceError::NoFeed(id));
        }
        let children = folder.children.clone();
        let listed: BTreeSet<&str> = entries.iter().map(|entry| entry.url.as_str()).collect();
        let delivered = self.delivered.remove(&id).unwrap_or_default();

        let mut sync = FeedSync::default();
        for child in children {
            if let ItemId::Tab(tab) = child
                && self.is_stale(tab, &delivered, &listed)
            {
                self.purge(child);
                sync.removed.push(tab);
            }
        }

        let present = self.homes_in(id);
        let mut remembered = BTreeSet::new();
        for entry in entries {
            let was_delivered = delivered.contains(&entry.url);
            let is_new =
                !was_delivered && !present.contains(&entry.url) && !remembered.contains(&entry.url);
            if is_new {
                let tab: TabId = ids.allocate();
                self.add_entry(id, tab, entry, sync.added.len(), now);
                sync.added.push(tab);
            }
            // An address the user had there first is not remembered: that tab is theirs.
            if is_new || was_delivered {
                remembered.insert(entry.url.clone());
            }
        }
        self.delivered.insert(id, remembered);
        Ok(sync)
    }

    /// Did this tab come from the feed, which no longer lists it, without the user using it?
    fn is_stale(&self, id: TabId, delivered: &BTreeSet<String>, listed: &BTreeSet<&str>) -> bool {
        self.tab(id).is_some_and(|tab| {
            let home = tab.home_url.as_ref();
            home.is_some_and(|home| delivered.contains(home) && !listed.contains(home.as_str()))
                && home == Some(&tab.url)
                && tab.custom_title.is_none()
                && tab.last_active_at == tab.created_at
        })
    }

    fn homes_in(&self, id: FolderId) -> BTreeSet<String> {
        self.tabs_in(id)
            .into_iter()
            .filter_map(|tab| self.tab(tab)?.home_url.clone())
            .collect()
    }

    fn add_entry(
        &mut self,
        folder: FolderId,
        id: TabId,
        entry: &FeedEntry,
        index: usize,
        now: Timestamp,
    ) {
        let mut tab = Tab::new(id, entry.url.as_str(), now);
        tab.title.clone_from(&entry.title);
        self.tabs.insert(id, tab);
        self.attach(id.into(), Destination::Folder { folder, index });
    }
}
