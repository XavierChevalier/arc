//! Finding where an item lives.

use super::{Destination, Workspace, WorkspaceError};
use crate::ids::{FolderId, ItemId, ProfileId, SpaceId, SplitId, TabId};
use std::collections::BTreeMap;

/// A list that holds items. Each item is in exactly one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Container {
    Favorites(ProfileId),
    Pinned(SpaceId),
    Today(SpaceId),
    Folder(FolderId),
    Split(SplitId),
}

/// The part of the sidebar an item belongs to, however deep it is nested.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Section {
    Favorites,
    Pinned,
    Today,
}

impl Section {
    /// Items that stay until the user removes them, and remember a home address.
    pub const fn is_kept(self) -> bool {
        !matches!(self, Self::Today)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Location {
    pub container: Container,
    pub index: usize,
    pub section: Section,
    /// `None` for favourites: every space of the profile shares them.
    pub space: Option<SpaceId>,
    /// Decides which cookies and storage the page uses.
    pub profile: ProfileId,
}

impl Container {
    /// `None` for a split: panes are placed with the split operations.
    pub const fn at(self, index: usize) -> Option<Destination> {
        match self {
            Self::Favorites(profile) => Some(Destination::Favorites { profile, index }),
            Self::Pinned(space) => Some(Destination::Pinned { space, index }),
            Self::Today(space) => Some(Destination::Today { space, index }),
            Self::Folder(folder) => Some(Destination::Folder { folder, index }),
            Self::Split(_) => None,
        }
    }
}

impl Destination {
    pub const fn container(self) -> Container {
        match self {
            Self::Favorites { profile, .. } => Container::Favorites(profile),
            Self::Pinned { space, .. } => Container::Pinned(space),
            Self::Today { space, .. } => Container::Today(space),
            Self::Folder { folder, .. } => Container::Folder(folder),
        }
    }

    pub const fn index(self) -> usize {
        match self {
            Self::Favorites { index, .. }
            | Self::Pinned { index, .. }
            | Self::Today { index, .. }
            | Self::Folder { index, .. } => index,
        }
    }
}

impl Workspace {
    /// Where an item lives, or `None` if it is not in the sidebar (closed, archived, never known).
    pub fn locate(&self, item: impl Into<ItemId>) -> Option<Location> {
        let (container, index) = self.find(item.into())?;
        let (section, space, profile) = self.root_of(container)?;
        Some(Location {
            container,
            index,
            section,
            space,
            profile,
        })
    }

    /// Where every tab lives, to look for many of them: [`Self::locate`] goes through the lists
    /// each time.
    pub fn locations(&self) -> BTreeMap<TabId, Location> {
        let mut found = BTreeMap::new();
        for profile in &self.profiles {
            let favorites = Location {
                container: Container::Favorites(profile.id),
                index: 0,
                section: Section::Favorites,
                space: None,
                profile: profile.id,
            };
            let tabs: Vec<ItemId> = profile.favorites.iter().map(|tab| (*tab).into()).collect();
            self.locate_all(&tabs, favorites, &mut found);
        }
        for space in &self.spaces {
            let pinned = Location {
                container: Container::Pinned(space.id),
                index: 0,
                section: Section::Pinned,
                space: Some(space.id),
                profile: space.profile,
            };
            let today = Location {
                container: Container::Today(space.id),
                section: Section::Today,
                ..pinned
            };
            self.locate_all(&space.pinned, pinned, &mut found);
            self.locate_all(&space.today, today, &mut found);
        }
        found
    }

    fn locate_all(&self, items: &[ItemId], list: Location, found: &mut BTreeMap<TabId, Location>) {
        for (index, item) in items.iter().enumerate() {
            match item {
                ItemId::Tab(tab) => {
                    found.insert(*tab, Location { index, ..list });
                }
                ItemId::Folder(id) => {
                    let container = Container::Folder(*id);
                    let children = self.folder(*id).map(|folder| folder.children.as_slice());
                    let inside = Location { container, ..list };
                    self.locate_all(children.unwrap_or_default(), inside, found);
                }
                ItemId::Split(id) => {
                    let container = Container::Split(*id);
                    let panes = self.split(*id).into_iter().flat_map(|split| &split.panes);
                    let panes: Vec<ItemId> = panes.map(|tab| (*tab).into()).collect();
                    self.locate_all(&panes, Location { container, ..list }, found);
                }
            }
        }
    }

    /// The tabs held by an item, in the order they are shown.
    pub fn tabs_in(&self, item: impl Into<ItemId>) -> Vec<TabId> {
        match item.into() {
            ItemId::Tab(id) => self.tab(id).map(|tab| tab.id).into_iter().collect(),
            ItemId::Split(id) => self.split(id).map_or_else(Vec::new, |s| s.panes.clone()),
            ItemId::Folder(id) => self
                .folder(id)
                .into_iter()
                .flat_map(|folder| &folder.children)
                .flat_map(|child| self.tabs_in(*child))
                .collect(),
        }
    }

    /// The item shown as a row for this one: the split of a pane, otherwise the item itself.
    pub fn row_of(&self, item: impl Into<ItemId>) -> ItemId {
        let item = item.into();
        match self.find(item) {
            Some((Container::Split(split), _)) => split.into(),
            _ => item,
        }
    }

    /// Like [`Self::find`], for operations that need the item to exist.
    pub(super) fn place_of(&self, item: ItemId) -> Result<(Container, usize), WorkspaceError> {
        self.find(item).ok_or(WorkspaceError::UnknownItem(item))
    }

    pub(super) fn find(&self, item: ItemId) -> Option<(Container, usize)> {
        let position = |items: &[ItemId]| items.iter().position(|other| *other == item);
        let in_space = || {
            self.spaces.iter().find_map(|space| {
                let pinned = position(&space.pinned).map(|at| (Container::Pinned(space.id), at));
                pinned.or_else(|| position(&space.today).map(|at| (Container::Today(space.id), at)))
            })
        };
        let in_folder = || {
            self.folders.values().find_map(|folder| {
                position(&folder.children).map(|at| (Container::Folder(folder.id), at))
            })
        };
        let in_tab_list = match item {
            ItemId::Tab(tab) => self.find_in_tab_lists(tab),
            ItemId::Folder(_) | ItemId::Split(_) => None,
        };
        in_tab_list.or_else(in_space).or_else(in_folder)
    }

    fn find_in_tab_lists(&self, tab: TabId) -> Option<(Container, usize)> {
        let position = |tabs: &[TabId]| tabs.iter().position(|other| *other == tab);
        let in_favorites = self.profiles.iter().find_map(|profile| {
            position(&profile.favorites).map(|at| (Container::Favorites(profile.id), at))
        });
        in_favorites.or_else(|| {
            self.splits
                .values()
                .find_map(|split| position(&split.panes).map(|at| (Container::Split(split.id), at)))
        })
    }

    fn root_of(&self, mut container: Container) -> Option<(Section, Option<SpaceId>, ProfileId)> {
        loop {
            container = match container {
                Container::Favorites(profile) => return Some((Section::Favorites, None, profile)),
                Container::Pinned(id) => {
                    return Some((Section::Pinned, Some(id), self.space(id)?.profile));
                }
                Container::Today(id) => {
                    return Some((Section::Today, Some(id), self.space(id)?.profile));
                }
                Container::Folder(folder) => self.find(folder.into())?.0,
                Container::Split(split) => self.find(split.into())?.0,
            };
        }
    }

    /// Folders around an item, from the closest to the outermost.
    pub(super) fn folders_around(&self, item: ItemId) -> Vec<FolderId> {
        let mut folders = Vec::new();
        let mut current = item;
        while let Some((container, _)) = self.find(current) {
            current = match container {
                Container::Folder(folder) => {
                    folders.push(folder);
                    folder.into()
                }
                Container::Split(split) => split.into(),
                Container::Favorites(_) | Container::Pinned(_) | Container::Today(_) => break,
            };
        }
        folders
    }

    /// Levels of folders an item brings with it: 0 for a tab or a split, 1 for a flat folder.
    pub(super) fn folder_levels(&self, item: ItemId) -> usize {
        let ItemId::Folder(id) = item else { return 0 };
        let children = self.folder(id).into_iter().flat_map(|f| &f.children);
        1 + children
            .map(|child| self.folder_levels(*child))
            .max()
            .unwrap_or(0)
    }
}
