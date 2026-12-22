//! What always holds.

use super::{
    MAX_ARCHIVE, MAX_FAVORITES, MAX_FOLDER_DEPTH, MAX_PANES, Section, Split, Workspace, ratios,
};
use crate::ids::{FolderId, ItemId, ProfileId, SpaceId, SplitId, TabId};
use std::collections::BTreeSet;

/// A broken rule. Seeing one means a bug in this module.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Violation {
    #[error("there is no profile")]
    NoProfile,
    #[error("there is no space")]
    NoSpace,
    #[error("several profiles are {0:?}")]
    RepeatedProfile(ProfileId),
    #[error("several spaces are {0:?}")]
    RepeatedSpace(SpaceId),
    #[error("{0:?} uses a profile that does not exist")]
    SpaceWithoutProfile(SpaceId),
    #[error("{0:?} has a theme that cannot be painted")]
    InvalidTheme(SpaceId),
    #[error("{0:?} is listed but does not exist")]
    Dangling(ItemId),
    #[error("{0:?} is listed twice")]
    Repeated(ItemId),
    #[error("{0:?} exists but is not listed")]
    Orphan(ItemId),
    #[error("{0:?} has too many favourites")]
    TooManyFavorites(ProfileId),
    #[error("{0:?} is among the items of the day")]
    FolderInToday(FolderId),
    #[error("{0:?} is nested too deep")]
    FolderTooDeep(FolderId),
    #[error("{0:?} has too few or too many panes")]
    PaneCount(SplitId),
    #[error("the sizes of {0:?} do not fill it, or leave a pane too thin")]
    PaneSizes(SplitId),
    #[error("{0:?} is kept but has no home")]
    MissingHome(TabId),
    #[error("{0:?} has a home but is not kept")]
    NeedlessHome(TabId),
    #[error("the archive is too long")]
    ArchiveTooLong,
    #[error("the archive is not sorted")]
    ArchiveOutOfOrder,
    #[error("{0:?} is archived twice, or archived and listed")]
    RepeatedInArchive(TabId),
    #[error("{0:?} remembers entries without having a feed")]
    EntriesWithoutFeed(FolderId),
}

impl Workspace {
    /// Every rule broken by the current state: none, whatever happened before. Meant for tests.
    pub fn violations(&self) -> Vec<Violation> {
        let mut audit = Audit {
            workspace: self,
            seen: BTreeSet::new(),
            found: Vec::new(),
        };
        audit.roots();
        audit.lists();
        audit.orphans();
        audit.archive();
        audit.feeds();
        audit.found
    }
}

struct Audit<'a> {
    workspace: &'a Workspace,
    seen: BTreeSet<ItemId>,
    found: Vec<Violation>,
}

impl Audit<'_> {
    fn check(&mut self, holds: bool, violation: Violation) {
        if !holds {
            self.found.push(violation);
        }
    }

    fn roots(&mut self) {
        let workspace = self.workspace;
        self.check(!workspace.profiles.is_empty(), Violation::NoProfile);
        self.check(!workspace.spaces.is_empty(), Violation::NoSpace);
        let mut profiles = BTreeSet::new();
        for profile in &workspace.profiles {
            let id = profile.id;
            self.check(profiles.insert(id), Violation::RepeatedProfile(id));
            let fits = profile.favorites.len() <= MAX_FAVORITES;
            self.check(fits, Violation::TooManyFavorites(id));
        }
        let mut spaces = BTreeSet::new();
        for space in &workspace.spaces {
            let id = space.id;
            self.check(spaces.insert(id), Violation::RepeatedSpace(id));
            let has_profile = profiles.contains(&space.profile);
            self.check(has_profile, Violation::SpaceWithoutProfile(id));
            self.check(space.theme.validate().is_ok(), Violation::InvalidTheme(id));
        }
    }

    fn lists(&mut self) {
        let workspace = self.workspace;
        for profile in &workspace.profiles {
            for tab in &profile.favorites {
                self.visit((*tab).into(), Section::Favorites, 0);
            }
        }
        for space in &workspace.spaces {
            for item in &space.pinned {
                self.visit(*item, Section::Pinned, 0);
            }
            for item in &space.today {
                self.visit(*item, Section::Today, 0);
            }
        }
    }

    fn visit(&mut self, item: ItemId, section: Section, depth: usize) {
        if !self.seen.insert(item) {
            self.found.push(Violation::Repeated(item));
            return;
        }
        let workspace = self.workspace;
        match item {
            ItemId::Tab(id) => {
                if let Some(tab) = workspace.tab(id) {
                    let has_home = tab.home_url.is_some();
                    let kept = section.is_kept();
                    self.check(has_home || !kept, Violation::MissingHome(id));
                    self.check(!has_home || kept, Violation::NeedlessHome(id));
                } else {
                    self.found.push(Violation::Dangling(item));
                }
            }
            ItemId::Split(id) => match workspace.split(id) {
                Some(split) => {
                    self.split(split);
                    for pane in &split.panes {
                        self.visit((*pane).into(), section, depth);
                    }
                }
                None => self.found.push(Violation::Dangling(item)),
            },
            ItemId::Folder(id) => {
                self.check(section.is_kept(), Violation::FolderInToday(id));
                self.check(depth < MAX_FOLDER_DEPTH, Violation::FolderTooDeep(id));
                match workspace.folder(id) {
                    Some(folder) => {
                        for child in &folder.children {
                            self.visit(*child, section, depth + 1);
                        }
                    }
                    None => self.found.push(Violation::Dangling(item)),
                }
            }
        }
    }

    fn split(&mut self, split: &Split) {
        let count = split.panes.len();
        let fits = (2..=MAX_PANES).contains(&count);
        self.check(fits, Violation::PaneCount(split.id));
        let sized = split.ratios.len() == count && ratios::are_valid(&split.ratios);
        self.check(sized, Violation::PaneSizes(split.id));
    }

    /// Also finds the folders that contain each other: no list of a space leads to them.
    fn orphans(&mut self) {
        let workspace = self.workspace;
        let tabs = workspace.tabs.keys().copied().map(ItemId::from);
        let folders = workspace.folders.keys().copied().map(ItemId::from);
        let splits = workspace.splits.keys().copied().map(ItemId::from);
        for item in tabs.chain(folders).chain(splits) {
            let listed = self.seen.contains(&item);
            self.check(listed, Violation::Orphan(item));
        }
    }

    fn archive(&mut self) {
        let workspace = self.workspace;
        let archive = &workspace.archive;
        self.check(archive.len() <= MAX_ARCHIVE, Violation::ArchiveTooLong);
        let sorted = archive.is_sorted_by(|a, b| a.archived_at >= b.archived_at);
        self.check(sorted, Violation::ArchiveOutOfOrder);
        let mut archived = BTreeSet::new();
        for entry in archive {
            let id = entry.tab.id;
            let is_new = archived.insert(id) && !workspace.tabs.contains_key(&id);
            self.check(is_new, Violation::RepeatedInArchive(id));
        }
    }

    fn feeds(&mut self) {
        let workspace = self.workspace;
        for id in workspace.delivered.keys() {
            let folder = workspace.folder(*id);
            let is_live = folder.is_some_and(|folder| folder.feed.is_some());
            self.check(is_live, Violation::EntriesWithoutFeed(*id));
        }
    }
}
