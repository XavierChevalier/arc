//! The primitives behind every move: checking a destination, taking an item out of its list and
//! putting it in another. Checks come first, so that nothing below can fail half-way.

use super::{
    Container, Destination, Folder, MAX_FAVORITES, MAX_FOLDER_DEPTH, Profile, Space, Split, Tab,
    Workspace, WorkspaceError, ratios,
};
use crate::ids::{FolderId, ItemId, ProfileId, SpaceId, SplitId, TabId};

pub(super) fn insert_at<T>(list: &mut Vec<T>, index: usize, value: T) {
    list.insert(index.min(list.len()), value);
}

/// Moves an element of a list, `to` being counted before the move.
pub(super) fn reorder<T>(list: &mut Vec<T>, from: usize, to: usize) {
    if from < list.len() {
        let value = list.remove(from);
        insert_at(list, if from < to { to - 1 } else { to }, value);
    }
}

/// Names lose their surrounding blanks, and must have something left.
pub(super) fn clean_name(name: &str) -> Result<String, WorkspaceError> {
    match name.trim() {
        "" => Err(WorkspaceError::BlankName),
        name => Ok(name.into()),
    }
}

impl Workspace {
    pub(super) fn require_profile(&self, id: ProfileId) -> Result<&Profile, WorkspaceError> {
        self.profile(id).ok_or(WorkspaceError::UnknownProfile(id))
    }

    pub(super) fn require_space(&self, id: SpaceId) -> Result<&Space, WorkspaceError> {
        self.space(id).ok_or(WorkspaceError::UnknownSpace(id))
    }

    pub(super) fn require_folder(&self, id: FolderId) -> Result<&Folder, WorkspaceError> {
        self.folder(id)
            .ok_or(WorkspaceError::UnknownItem(id.into()))
    }

    pub(super) fn require_split(&self, id: SplitId) -> Result<&Split, WorkspaceError> {
        self.split(id).ok_or(WorkspaceError::UnknownItem(id.into()))
    }

    pub(super) fn profile_mut(&mut self, id: ProfileId) -> Result<&mut Profile, WorkspaceError> {
        self.profiles
            .iter_mut()
            .find(|profile| profile.id == id)
            .ok_or(WorkspaceError::UnknownProfile(id))
    }

    pub(super) fn space_mut(&mut self, id: SpaceId) -> Result<&mut Space, WorkspaceError> {
        self.spaces
            .iter_mut()
            .find(|space| space.id == id)
            .ok_or(WorkspaceError::UnknownSpace(id))
    }

    pub(super) fn tab_mut(&mut self, id: TabId) -> Result<&mut Tab, WorkspaceError> {
        self.tabs
            .get_mut(&id)
            .ok_or(WorkspaceError::UnknownItem(id.into()))
    }

    pub(super) fn folder_mut(&mut self, id: FolderId) -> Result<&mut Folder, WorkspaceError> {
        self.folders
            .get_mut(&id)
            .ok_or(WorkspaceError::UnknownItem(id.into()))
    }

    pub(super) fn split_mut(&mut self, id: SplitId) -> Result<&mut Split, WorkspaceError> {
        self.splits
            .get_mut(&id)
            .ok_or(WorkspaceError::UnknownItem(id.into()))
    }

    /// May this item, new or already placed elsewhere, go there?
    pub(super) fn check_destination(
        &self,
        item: ItemId,
        destination: Destination,
    ) -> Result<(), WorkspaceError> {
        match destination {
            Destination::Favorites { profile, .. } => {
                let favorites = &self.require_profile(profile)?.favorites;
                let ItemId::Tab(tab) = item else {
                    return Err(WorkspaceError::FavoritesHoldTabsOnly);
                };
                if favorites.len() >= MAX_FAVORITES && !favorites.contains(&tab) {
                    return Err(WorkspaceError::FavoritesFull);
                }
            }
            Destination::Pinned { space, .. } => {
                self.require_space(space)?;
            }
            Destination::Today { space, .. } => {
                self.require_space(space)?;
                if matches!(item, ItemId::Folder(_)) {
                    return Err(WorkspaceError::FolderInToday);
                }
            }
            Destination::Folder { folder, .. } => {
                self.require_folder(folder)?;
                let mut around = self.folders_around(folder.into());
                around.push(folder);
                if around.iter().any(|outer| ItemId::Folder(*outer) == item) {
                    return Err(WorkspaceError::FolderInItself);
                }
                if around.len() + self.folder_levels(item) > MAX_FOLDER_DEPTH {
                    return Err(WorkspaceError::FolderTooDeep);
                }
            }
        }
        Ok(())
    }

    /// Puts an item that is in no list at a destination checked beforehand.
    pub(super) fn attach(&mut self, item: ItemId, destination: Destination) {
        let index = destination.index();
        match (destination, item) {
            (Destination::Favorites { profile, .. }, ItemId::Tab(tab)) => {
                if let Ok(profile) = self.profile_mut(profile) {
                    insert_at(&mut profile.favorites, index, tab);
                }
            }
            _ => {
                if let Some(list) = self.items_mut(destination.container()) {
                    insert_at(list, index, item);
                }
            }
        }
        self.settle_homes(item);
    }

    /// Takes an item out of its list. A split left with a single pane becomes that tab.
    pub(super) fn detach(&mut self, item: ItemId) {
        let Some((container, index)) = self.find(item) else {
            return;
        };
        match container {
            Container::Favorites(id) => {
                if let Ok(profile) = self.profile_mut(id) {
                    profile.favorites.remove(index);
                }
            }
            Container::Split(id) => self.take_pane(id, index),
            Container::Pinned(_) | Container::Today(_) | Container::Folder(_) => {
                if let Some(list) = self.items_mut(container) {
                    list.remove(index);
                }
            }
        }
    }

    fn take_pane(&mut self, id: SplitId, index: usize) {
        let Ok(split) = self.split_mut(id) else {
            return;
        };
        split.panes.remove(index);
        split.ratios = ratios::without(&split.ratios, index);
        if let [last] = split.panes[..] {
            self.replace(id.into(), &[last.into()]);
            self.splits.remove(&id);
        }
    }

    /// Swaps a row for others, in place. Does nothing for an item that is not a row.
    pub(super) fn replace(&mut self, item: ItemId, others: &[ItemId]) {
        if let Some((container, index)) = self.find(item)
            && let Some(list) = self.items_mut(container)
        {
            list.splice(index..=index, others.iter().copied());
        }
    }

    /// The list behind a container, for those that hold any kind of item.
    fn items_mut(&mut self, container: Container) -> Option<&mut Vec<ItemId>> {
        match container {
            Container::Pinned(id) => self.space_mut(id).ok().map(|space| &mut space.pinned),
            Container::Today(id) => self.space_mut(id).ok().map(|space| &mut space.today),
            Container::Folder(id) => self.folder_mut(id).ok().map(|f| &mut f.children),
            Container::Favorites(_) | Container::Split(_) => None,
        }
    }

    /// Kept tabs remember a home address, the tabs of the day have none.
    pub(super) fn settle_homes(&mut self, item: ItemId) {
        let kept = self
            .locate(item)
            .is_some_and(|location| location.section.is_kept());
        self.mark_homes(item, kept);
    }

    pub(super) fn mark_homes(&mut self, item: ItemId, kept: bool) {
        for id in self.tabs_in(item) {
            if let Some(tab) = self.tabs.get_mut(&id) {
                if kept {
                    tab.home_url.get_or_insert_with(|| tab.url.clone());
                } else {
                    tab.home_url = None;
                }
            }
        }
    }

    /// Removes an item and all it contains. Returns its tabs in the order they were shown.
    pub(super) fn purge(&mut self, item: ItemId) -> Vec<Tab> {
        self.detach(item);
        let mut tabs = Vec::new();
        self.forget(item, &mut tabs);
        tabs
    }

    fn forget(&mut self, item: ItemId, tabs: &mut Vec<Tab>) {
        match item {
            ItemId::Tab(id) => tabs.extend(self.tabs.remove(&id)),
            ItemId::Split(id) => {
                let split = self.splits.remove(&id);
                for pane in split.into_iter().flat_map(|split| split.panes) {
                    tabs.extend(self.tabs.remove(&pane));
                }
            }
            ItemId::Folder(id) => {
                self.delivered.remove(&id);
                let folder = self.folders.remove(&id);
                for child in folder.into_iter().flat_map(|folder| folder.children) {
                    self.forget(child, tabs);
                }
            }
        }
    }
}
