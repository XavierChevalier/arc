//! Folders of the pinned list.

use super::placement::clean_name;
use super::{
    ArchiveReason, Container, Destination, FeedSource, Folder, MAX_FOLDER_DEPTH, Workspace,
    WorkspaceError,
};
use crate::ids::{FolderId, IdSequence, ItemId, TabId};
use crate::time::Timestamp;

/// What happens to the content of a deleted folder.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FolderContent {
    /// It takes the place of the folder.
    Keep,
    Archive,
}

impl Workspace {
    /// Adds an empty folder. Folders live among the pinned items, or in another folder.
    pub fn create_folder(
        &mut self,
        ids: &mut IdSequence,
        name: &str,
        destination: Destination,
    ) -> Result<FolderId, WorkspaceError> {
        let name = clean_name(name)?;
        let id: FolderId = ids.allocate();
        self.check_destination(id.into(), destination)?;
        self.place_new_folder(id, name, destination);
        Ok(id)
    }

    /// Gathers items, in the order given, in a new folder that takes the place of the first one.
    ///
    /// If that one is an item of the day, the folder goes after the pinned items of its space.
    /// Items that are inside another item of the selection simply follow it.
    pub fn wrap_in_folder(
        &mut self,
        ids: &mut IdSequence,
        name: &str,
        items: &[ItemId],
    ) -> Result<FolderId, WorkspaceError> {
        let name = clean_name(name)?;
        let items = self.outermost(items)?;
        let first = *items.first().ok_or(WorkspaceError::NothingToWrap)?;
        let (container, index) = self.place_of(self.row_of(first))?;
        let destination = match container {
            Container::Today(space) => Destination::Pinned {
                space,
                index: usize::MAX,
            },
            _ => container
                .at(index)
                .ok_or(WorkspaceError::UnknownItem(first))?,
        };
        let id: FolderId = ids.allocate();
        self.check_destination(id.into(), destination)?;
        let levels = items.iter().map(|item| self.folder_levels(*item)).max();
        let around = self.folders_around(first).len();
        if around + 1 + levels.unwrap_or(0) > MAX_FOLDER_DEPTH {
            return Err(WorkspaceError::FolderTooDeep);
        }

        self.place_new_folder(id, name, destination);
        for item in items {
            self.detach(item);
            self.attach(
                item,
                Destination::Folder {
                    folder: id,
                    index: usize::MAX,
                },
            );
        }
        Ok(id)
    }

    fn place_new_folder(&mut self, id: FolderId, name: String, destination: Destination) {
        self.folders.insert(
            id,
            Folder {
                id,
                name,
                icon: None,
                collapsed: false,
                children: Vec::new(),
                feed: None,
            },
        );
        self.attach(id.into(), destination);
    }

    /// The selection without repetitions, nor items already inside another selected one.
    fn outermost(&self, items: &[ItemId]) -> Result<Vec<ItemId>, WorkspaceError> {
        let mut kept: Vec<ItemId> = Vec::new();
        for item in items {
            self.place_of(*item)?;
            let row = self.row_of(*item);
            let mut around = self.folders_around(*item).into_iter().map(ItemId::from);
            let inside_another = (row != *item && items.contains(&row))
                || around.any(|folder| items.contains(&folder));
            if !inside_another && !kept.contains(item) {
                kept.push(*item);
            }
        }
        Ok(kept)
    }

    /// Deletes a folder. Returns the tabs that were archived with it.
    pub fn delete_folder(
        &mut self,
        id: FolderId,
        content: FolderContent,
        now: Timestamp,
    ) -> Result<Vec<TabId>, WorkspaceError> {
        let children = self.require_folder(id)?.children.clone();
        match content {
            FolderContent::Keep => {
                self.replace(id.into(), &children);
                self.folders.remove(&id);
                self.delivered.remove(&id);
                Ok(Vec::new())
            }
            FolderContent::Archive => self.archive_item(id, ArchiveReason::Closed, now),
        }
    }

    pub fn set_collapsed(&mut self, id: FolderId, collapsed: bool) -> Result<(), WorkspaceError> {
        self.folder_mut(id)?.collapsed = collapsed;
        Ok(())
    }

    /// An emoji, or the name of a glyph from the built-in set; `None` for the plain folder.
    pub fn set_folder_icon(
        &mut self,
        id: FolderId,
        icon: Option<String>,
    ) -> Result<(), WorkspaceError> {
        self.folder_mut(id)?.icon = icon;
        Ok(())
    }

    /// Turns a folder into a live one, changes its feed, or makes it an ordinary folder again. The
    /// tabs it holds stay.
    pub fn set_feed(
        &mut self,
        id: FolderId,
        feed: Option<FeedSource>,
    ) -> Result<(), WorkspaceError> {
        let folder = self.folder_mut(id)?;
        let address = |feed: &Option<FeedSource>| feed.as_ref().map(|feed| feed.url.clone());
        let same_feed = address(&folder.feed) == address(&feed);
        folder.feed = feed;
        if !same_feed {
            self.delivered.remove(&id);
        }
        Ok(())
    }
}
