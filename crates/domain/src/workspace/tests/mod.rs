//! Behaviour of the workspace, seen through its public interface.

mod archive;
mod audit;
mod departed;
mod folders;
mod items;
mod live_folders;
mod moves;
mod order;
mod properties;
mod repair;
mod search;
mod spaces;
mod splits;

use super::*;
use crate::ids::{FolderId, IdSequence, ItemId, ProfileId, SpaceId, SplitId, TabId};
use crate::time::{MINUTE, Timestamp};

const END: usize = usize::MAX;

/// A new workspace and shortcuts to fill it. Every test ends with a check of the invariants.
struct World {
    ws: Workspace,
    ids: IdSequence,
    now: Timestamp,
    profile: ProfileId,
    space: SpaceId,
}

impl World {
    fn new() -> Self {
        let mut ids = IdSequence::default();
        let ws = Workspace::new_default(&mut ids, "Personal", "Home");
        Self {
            profile: ws.profiles()[0].id,
            space: ws.spaces()[0].id,
            ws,
            ids,
            now: Timestamp(1_000_000),
        }
    }

    fn later(&mut self, millis: i64) -> Timestamp {
        self.now = self.now.plus(millis);
        self.now
    }

    fn today(&self) -> Destination {
        Destination::Today {
            space: self.space,
            index: END,
        }
    }

    fn pinned(&self) -> Destination {
        Destination::Pinned {
            space: self.space,
            index: END,
        }
    }

    fn favorites(&self) -> Destination {
        Destination::Favorites {
            profile: self.profile,
            index: END,
        }
    }

    /// Adds a tab showing `https://site<id>.test/`.
    fn tab(&mut self, destination: Destination) -> TabId {
        let id: TabId = self.ids.allocate();
        self.now = self.now.plus(MINUTE);
        let tab = Tab::new(id, format!("https://site{}.test/", id.0), self.now);
        self.ws.insert_tab(tab, destination).unwrap();
        id
    }

    fn tabs<const N: usize>(&mut self, destination: Destination) -> [TabId; N] {
        std::array::from_fn(|_| self.tab(destination))
    }

    fn folder(&mut self, destination: Destination) -> FolderId {
        self.ws
            .create_folder(&mut self.ids, "Folder", destination)
            .unwrap()
    }

    fn split(&mut self, panes: &[TabId]) -> SplitId {
        let first = self
            .ws
            .split_with(&mut self.ids, panes[0], panes[1], SplitSide::Right)
            .unwrap();
        for pane in &panes[2..] {
            self.ws.add_pane(first, *pane, END).unwrap();
        }
        first
    }

    fn other_space(&mut self, profile: ProfileId) -> SpaceId {
        let new = NewSpace {
            name: "Work".into(),
            icon: "leaf".into(),
            theme: self.ws.spaces()[0].theme.clone(),
            profile,
        };
        self.ws.create_space(&mut self.ids, new).unwrap()
    }

    fn other_profile(&mut self) -> ProfileId {
        self.ws
            .create_profile(&mut self.ids, "Work", ArchiveAfter::OneDay)
            .unwrap()
    }

    fn pinned_items(&self) -> Vec<ItemId> {
        self.ws.space(self.space).unwrap().pinned.clone()
    }

    fn today_items(&self) -> Vec<ItemId> {
        self.ws.space(self.space).unwrap().today.clone()
    }

    fn favorite_tabs(&self) -> Vec<TabId> {
        self.ws.profile(self.profile).unwrap().favorites.clone()
    }

    fn home_of(&self, tab: TabId) -> Option<&str> {
        self.ws.tab(tab).unwrap().home_url.as_deref()
    }

    fn archived(&self) -> Vec<TabId> {
        self.ws.archive().iter().map(|entry| entry.tab.id).collect()
    }
}

impl Drop for World {
    fn drop(&mut self) {
        if !std::thread::panicking() {
            assert_eq!(self.ws.violations(), []);
        }
    }
}

fn inside(folder: FolderId) -> Destination {
    Destination::Folder { folder, index: END }
}

fn items<T: Copy + Into<ItemId>>(ids: &[T]) -> Vec<ItemId> {
    ids.iter().copied().map(Into::into).collect()
}

#[test]
fn a_new_workspace_has_one_profile_and_one_empty_space() {
    let world = World::new();
    let [space] = world.ws.spaces() else {
        panic!("expected one space");
    };
    assert_eq!(space.name, "Home");
    assert_eq!(space.profile, world.profile);
    assert_eq!(world.ws.profiles()[0].name, "Personal");
    assert_eq!(world.ws.tab_count(), 0);
}

#[test]
fn a_private_window_shares_no_profile_with_the_regular_workspace() {
    let mut world = World::new();
    let private = Workspace::new_private(&mut world.ids, "Private");
    assert!(world.ws.profile(private.profiles()[0].id).is_none());
    assert_eq!(private.violations(), []);
}

#[test]
fn nothing_expires_in_a_private_window() {
    let private = Workspace::new_private(&mut IdSequence::default(), "Private");
    assert_eq!(private.profiles()[0].archive_after, ArchiveAfter::Never);
}
