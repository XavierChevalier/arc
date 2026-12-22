//! Closing tabs, and getting them back.

use super::{ArchiveReason, ArchivedTab, Destination, MAX_ARCHIVE, Workspace, WorkspaceError};
use crate::ids::{ItemId, SpaceId, TabId};
use crate::time::Timestamp;

/// What closing an item did. In both cases the pages of these tabs should be unloaded.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Closed {
    Archived(Vec<TabId>),
    /// Pinned tabs and favourites stay in the sidebar.
    Kept(Vec<TabId>),
}

impl Closed {
    pub fn tabs(&self) -> &[TabId] {
        match self {
            Self::Archived(tabs) | Self::Kept(tabs) => tabs,
        }
    }
}

impl Workspace {
    /// Closes an item: the tabs of the day go to the archive, kept items stay.
    pub fn close(
        &mut self,
        item: impl Into<ItemId>,
        now: Timestamp,
    ) -> Result<Closed, WorkspaceError> {
        let item = item.into();
        let location = self.locate(item).ok_or(WorkspaceError::UnknownItem(item))?;
        if location.section.is_kept() {
            Ok(Closed::Kept(self.tabs_in(item)))
        } else {
            self.archive_item(item, ArchiveReason::Closed, now)
                .map(Closed::Archived)
        }
    }

    /// Archives an item wherever it is, kept or not. Returns its tabs.
    pub fn archive_item(
        &mut self,
        item: impl Into<ItemId>,
        reason: ArchiveReason,
        now: Timestamp,
    ) -> Result<Vec<TabId>, WorkspaceError> {
        let item = item.into();
        let location = self.locate(item).ok_or(WorkspaceError::UnknownItem(item))?;
        let space = location
            .space
            .unwrap_or_else(|| self.space_for(location.profile));
        Ok(self.put_away(vec![item], space, reason, now))
    }

    /// Moves items to the archive, where they read in the same order. Returns their tabs.
    pub(super) fn put_away(
        &mut self,
        items: Vec<ItemId>,
        space: SpaceId,
        reason: ArchiveReason,
        now: Timestamp,
    ) -> Vec<TabId> {
        // The order of the archive is the order of the closings, even if the clock went back.
        let latest = self.archive.first().map_or(now, |entry| entry.archived_at);
        let archived_at = now.max(latest);
        let entries: Vec<ArchivedTab> = items
            .into_iter()
            .flat_map(|item| self.purge(item))
            .map(|tab| ArchivedTab {
                tab,
                space,
                archived_at,
                reason,
            })
            .collect();
        let tabs = entries.iter().map(|entry| entry.tab.id).collect();
        self.archive.splice(0..0, entries);
        self.archive.truncate(MAX_ARCHIVE);
        tabs
    }

    /// Brings an archived tab back at the top of the day of its space, or of `fallback` if that
    /// space is gone. Returns the space.
    pub fn restore(
        &mut self,
        tab: TabId,
        fallback: SpaceId,
        now: Timestamp,
    ) -> Result<SpaceId, WorkspaceError> {
        let index = self.archive_index(tab)?;
        let origin = self.archive[index].space;
        let space = if self.space(origin).is_some() {
            origin
        } else {
            fallback
        };
        self.require_space(space)?;
        self.unarchive(tab, now)?;
        self.attach(tab.into(), Destination::Today { space, index: 0 });
        Ok(space)
    }

    /// Takes a tab out of the archive, in no list yet.
    pub(super) fn unarchive(&mut self, tab: TabId, now: Timestamp) -> Result<(), WorkspaceError> {
        let index = self.archive_index(tab)?;
        let mut restored = self.archive.remove(index).tab;
        // Otherwise a tab that expired would expire again at once.
        restored.last_active_at = restored.last_active_at.max(now);
        self.tabs.insert(tab, restored);
        Ok(())
    }

    /// Restores the last tab the user got rid of. Tabs that expired by themselves do not count.
    /// `None` if there is nothing to reopen.
    pub fn reopen_last_closed(
        &mut self,
        fallback: SpaceId,
        now: Timestamp,
    ) -> Result<Option<TabId>, WorkspaceError> {
        let last = self
            .archive
            .iter()
            .find(|entry| entry.reason != ArchiveReason::Expired)
            .map(|entry| entry.tab.id);
        if let Some(tab) = last {
            self.restore(tab, fallback, now)?;
        }
        Ok(last)
    }

    /// Forgets an archived tab for good.
    pub fn remove_from_archive(&mut self, tab: TabId) -> Result<(), WorkspaceError> {
        let index = self.archive_index(tab)?;
        self.archive.remove(index);
        Ok(())
    }

    pub fn clear_archive(&mut self) {
        self.archive.clear();
    }

    fn archive_index(&self, tab: TabId) -> Result<usize, WorkspaceError> {
        self.archive
            .iter()
            .position(|entry| entry.tab.id == tab)
            .ok_or(WorkspaceError::NotArchived(tab))
    }
}
