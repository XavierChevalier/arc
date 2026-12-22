//! Aggregate root of the user's tabs: profiles, spaces, folders, splits, favourites and archive.
//!
//! The state changes only through the methods of [`Workspace`], which share three conventions:
//!
//! - an index counts positions *before* the operation, and one past the end means "at the end";
//! - a refused operation returns a [`WorkspaceError`] and changes nothing;
//! - operations that take tabs away return them, so that the caller can close their pages.
//!
//! What always holds is spelled out in [`Violation`], and checked by [`Workspace::violations`].

mod archive;
mod bulk;
mod departed;
mod error;
mod folders;
mod homes;
mod invariants;
mod items;
mod live_folders;
mod location;
mod model;
mod moves;
mod order;
mod placement;
mod profiles;
mod ratios;
mod repair;
mod saved;
mod search;
mod spaces;
mod splits;
#[cfg(test)]
mod tests;

pub use archive::Closed;
pub use departed::Departed;
pub use error::WorkspaceError;
pub use folders::FolderContent;
pub use invariants::Violation;
pub use live_folders::FeedSync;
pub use location::{Container, Location, Section};
pub use model::*;
pub use order::Row;
pub use profiles::ProfileUpdate;
pub use spaces::{NewSpace, SpaceUpdate};

use crate::ids::{FolderId, IdSequence, ProfileId, SpaceId, SplitId, TabId};
use crate::theme::SpaceTheme;
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};

/// Everything the sidebar shows, and the archive behind it.
///
/// Reading a saved workspace repairs it: whatever the file contains, the result is valid. Call
/// [`Workspace::reserve_ids`] after loading, in case the file is ahead of the id sequence.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(from = "saved::Saved")]
pub struct Workspace {
    profiles: Vec<Profile>,
    spaces: Vec<Space>,
    tabs: BTreeMap<TabId, Tab>,
    folders: BTreeMap<FolderId, Folder>,
    splits: BTreeMap<SplitId, Split>,
    /// Most recent first.
    archive: Vec<ArchivedTab>,
    /// Addresses each live folder received from its feed the last time it was refreshed. Lets a
    /// refresh tell a new entry from one the user removed.
    delivered: BTreeMap<FolderId, BTreeSet<String>>,
}

impl Workspace {
    /// What a new user starts with: one profile and one empty space.
    pub fn new_default(ids: &mut IdSequence, profile_name: &str, space_name: &str) -> Self {
        let profile = Profile {
            id: ids.allocate(),
            name: profile_name.trim().into(),
            favorites: Vec::new(),
            archive_after: ArchiveAfter::default(),
        };
        let space = Space {
            id: ids.allocate(),
            name: space_name.trim().into(),
            icon: spaces::DEFAULT_ICON.into(),
            theme: SpaceTheme::default(),
            profile: profile.id,
            pinned: Vec::new(),
            today: Vec::new(),
        };
        Self::with(profile, space)
    }

    /// The workspace of a private window, meant to be dropped with the window and never saved.
    ///
    /// It has a profile of its own, so that no page shares its storage with a regular one, and
    /// nothing expires: the window is short-lived already.
    pub fn new_private(ids: &mut IdSequence, name: &str) -> Self {
        let mut workspace = Self::new_default(ids, name, name);
        for profile in &mut workspace.profiles {
            profile.archive_after = ArchiveAfter::Never;
        }
        for space in &mut workspace.spaces {
            space.icon = spaces::PRIVATE_ICON.into();
            space.theme = spaces::private_theme();
        }
        workspace
    }

    fn with(profile: Profile, space: Space) -> Self {
        Self {
            profiles: vec![profile],
            spaces: vec![space],
            tabs: BTreeMap::new(),
            folders: BTreeMap::new(),
            splits: BTreeMap::new(),
            archive: Vec::new(),
            delivered: BTreeMap::new(),
        }
    }

    pub fn profiles(&self) -> &[Profile] {
        &self.profiles
    }

    pub fn profile(&self, id: ProfileId) -> Option<&Profile> {
        self.profiles.iter().find(|profile| profile.id == id)
    }

    pub fn spaces(&self) -> &[Space] {
        &self.spaces
    }

    pub fn space(&self, id: SpaceId) -> Option<&Space> {
        self.spaces.iter().find(|space| space.id == id)
    }

    /// Every tab of the sidebar, in no meaningful order.
    pub fn tabs(&self) -> impl Iterator<Item = &Tab> {
        self.tabs.values()
    }

    pub fn tab(&self, id: TabId) -> Option<&Tab> {
        self.tabs.get(&id)
    }

    pub fn tab_count(&self) -> usize {
        self.tabs.len()
    }

    pub fn folders(&self) -> impl Iterator<Item = &Folder> {
        self.folders.values()
    }

    pub fn folder(&self, id: FolderId) -> Option<&Folder> {
        self.folders.get(&id)
    }

    pub fn splits(&self) -> impl Iterator<Item = &Split> {
        self.splits.values()
    }

    pub fn split(&self, id: SplitId) -> Option<&Split> {
        self.splits.get(&id)
    }

    /// The split that shows this tab, if any.
    pub fn split_of(&self, tab: TabId) -> Option<&Split> {
        self.splits
            .values()
            .find(|split| split.panes.contains(&tab))
    }

    /// Most recently archived first.
    pub fn archive(&self) -> &[ArchivedTab] {
        &self.archive
    }
}
