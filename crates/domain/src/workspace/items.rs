//! Tabs entering, changing and leaving the sidebar.

use super::placement::clean_name;
use super::{Container, Destination, Tab, Workspace, WorkspaceError};
use crate::ids::{FolderId, IdSequence, ItemId, SplitId, TabId};
use crate::time::Timestamp;

impl Workspace {
    /// Adds a tab. It keeps its id, so that a preview or a page dragged from another window can
    /// join the sidebar without reloading.
    pub fn insert_tab(&mut self, tab: Tab, destination: Destination) -> Result<(), WorkspaceError> {
        let id = tab.id;
        if self.tabs.contains_key(&id) || self.archive.iter().any(|entry| entry.tab.id == id) {
            return Err(WorkspaceError::DuplicateTab(id));
        }
        self.check_destination(id.into(), destination)?;
        self.tabs.insert(id, tab);
        self.attach(id.into(), destination);
        Ok(())
    }

    /// Removes an item and all it contains without archiving anything. Returns its tabs.
    pub fn remove(&mut self, item: impl Into<ItemId>) -> Result<Vec<TabId>, WorkspaceError> {
        let item = item.into();
        self.place_of(item)?;
        Ok(self.purge(item).into_iter().map(|tab| tab.id).collect())
    }

    /// Copies an item, with all it contains, right after the original. The copy of a pane lands
    /// after its split.
    pub fn duplicate(
        &mut self,
        item: impl Into<ItemId>,
        ids: &mut IdSequence,
        now: Timestamp,
    ) -> Result<ItemId, WorkspaceError> {
        let item = item.into();
        self.place_of(item)?;
        let (container, index) = self.place_of(self.row_of(item))?;
        let destination = container
            .at(index + 1)
            .ok_or(WorkspaceError::UnknownItem(item))?;
        // The original stands for its copy, except that it already counts among the favourites.
        if let Container::Favorites(profile) = container
            && self.require_profile(profile)?.favorites.len() >= super::MAX_FAVORITES
        {
            return Err(WorkspaceError::FavoritesFull);
        }
        let copy = self
            .copy(item, ids, now)
            .ok_or(WorkspaceError::UnknownItem(item))?;
        self.attach(copy, destination);
        Ok(copy)
    }

    /// Clones an item under new ids, leaving the result out of any list.
    fn copy(&mut self, item: ItemId, ids: &mut IdSequence, now: Timestamp) -> Option<ItemId> {
        match item {
            ItemId::Tab(original) => {
                let id: TabId = ids.allocate();
                let tab = Tab {
                    id,
                    created_at: now,
                    last_active_at: now,
                    ..self.tab(original)?.clone()
                };
                self.tabs.insert(id, tab);
                Some(id.into())
            }
            ItemId::Split(original) => {
                let mut split = self.split(original)?.clone();
                split.id = ids.allocate::<SplitId>();
                for pane in &mut split.panes {
                    if let ItemId::Tab(copy) = self.copy((*pane).into(), ids, now)? {
                        *pane = copy;
                    }
                }
                let id = split.id;
                self.splits.insert(id, split);
                Some(id.into())
            }
            ItemId::Folder(original) => {
                let mut folder = self.folder(original)?.clone();
                folder.id = ids.allocate::<FolderId>();
                for child in &mut folder.children {
                    *child = self.copy(*child, ids, now)?;
                }
                let id = folder.id;
                self.folders.insert(id, folder);
                if let Some(urls) = self.delivered.get(&original).cloned() {
                    self.delivered.insert(id, urls);
                }
                Some(id.into())
            }
        }
    }

    /// Names an item. A blank name gives a tab or a split its automatic title back; a folder has
    /// no other title, so it must have a name.
    pub fn rename(&mut self, item: impl Into<ItemId>, name: &str) -> Result<(), WorkspaceError> {
        let name = clean_name(name);
        match item.into() {
            ItemId::Tab(id) => self.tab_mut(id)?.custom_title = name.ok(),
            ItemId::Split(id) => self.split_mut(id)?.custom_title = name.ok(),
            ItemId::Folder(id) => {
                let folder = self.folder_mut(id)?;
                folder.name = name?;
            }
        }
        Ok(())
    }

    /// The page moved to another address.
    pub fn set_url(&mut self, tab: TabId, url: impl Into<String>) -> Result<(), WorkspaceError> {
        self.tab_mut(tab)?.url = url.into();
        Ok(())
    }

    /// The page reported its title.
    pub fn set_title(
        &mut self,
        tab: TabId,
        title: impl Into<String>,
    ) -> Result<(), WorkspaceError> {
        self.tab_mut(tab)?.title = title.into();
        Ok(())
    }

    pub fn set_favicon(
        &mut self,
        tab: TabId,
        favicon: Option<String>,
    ) -> Result<(), WorkspaceError> {
        self.tab_mut(tab)?.favicon = favicon;
        Ok(())
    }

    /// The user looked at the tab: its time before expiry starts again.
    pub fn touch(&mut self, tab: TabId, now: Timestamp) -> Result<(), WorkspaceError> {
        let tab = self.tab_mut(tab)?;
        tab.last_active_at = tab.last_active_at.max(now);
        Ok(())
    }
}
