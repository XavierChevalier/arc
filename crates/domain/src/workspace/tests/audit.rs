//! The audit itself. Every other test trusts it: one that sees nothing would let them all pass.

use super::*;
use crate::ids::ItemId::{Folder as InFolder, Split as InSplit, Tab as InTab};
use crate::workspace::Violation::*;
use std::collections::BTreeSet;

const GHOST: u64 = 999;

/// A folder with a tab, a split of two tabs, a tab of the day and an archived one.
struct Furnished {
    ws: Workspace,
    profile: ProfileId,
    space: SpaceId,
    folder: FolderId,
    split: SplitId,
    pinned: TabId,
    today: TabId,
    archived: TabId,
}

fn furnished() -> Furnished {
    let mut world = World::new();
    let folder = world.folder(world.pinned());
    let pinned = world.tab(inside(folder));
    let panes: [TabId; 2] = world.tabs(world.today());
    let split = world.split(&panes);
    let today = world.tab(world.today());
    let archived = world.tab(world.today());
    let reason = ArchiveReason::Closed;
    world.ws.archive_item(archived, reason, world.now).unwrap();
    Furnished {
        ws: world.ws.clone(),
        profile: world.profile,
        space: world.space,
        folder,
        split,
        pinned,
        today,
        archived,
    }
}

/// What the audit says once the workspace was damaged.
fn after(damage: impl FnOnce(&mut Furnished)) -> Vec<Violation> {
    let mut furnished = furnished();
    assert_eq!(furnished.ws.violations(), []);
    damage(&mut furnished);
    furnished.ws.violations()
}

#[test]
fn a_workspace_without_a_profile_or_a_space_is_reported() {
    let found = after(|it| it.ws.profiles.clear());
    assert_eq!(found, [NoProfile, SpaceWithoutProfile(furnished().space)]);
    let found = after(|it| it.ws.spaces.clear());
    assert!(found.contains(&NoSpace), "{found:?}");
}

#[test]
fn an_id_used_twice_is_reported() {
    let it = furnished();
    let again = it.ws.profiles[0].clone();
    let found = after(|it| it.ws.profiles.push(again));
    assert_eq!(found, [RepeatedProfile(it.profile)]);
    let empty = Space {
        pinned: Vec::new(),
        today: Vec::new(),
        ..it.ws.spaces[0].clone()
    };
    let found = after(|it| it.ws.spaces.push(empty));
    assert_eq!(found, [RepeatedSpace(it.space)]);
}

#[test]
fn a_theme_that_cannot_be_painted_is_reported() {
    let found = after(|it| it.ws.spaces[0].theme.colors.clear());
    assert_eq!(found, [InvalidTheme(furnished().space)]);
}

#[test]
fn an_item_that_does_not_exist_is_reported_whatever_its_kind() {
    for item in [
        InTab(TabId(GHOST)),
        InFolder(FolderId(GHOST)),
        InSplit(SplitId(GHOST)),
    ] {
        let found = after(|it| it.ws.spaces[0].pinned.push(item));
        assert_eq!(found, [Dangling(item)]);
    }
}

#[test]
fn an_item_listed_twice_or_nowhere_is_reported() {
    let it = furnished();
    let today = it.today;
    let found = after(|it| it.ws.spaces[0].today.push(today.into()));
    assert_eq!(found, [Repeated(today.into())]);
    let found = after(|it| it.ws.spaces[0].today.retain(|item| *item != today.into()));
    assert_eq!(found, [Orphan(today.into())]);
}

#[test]
fn folders_and_homes_out_of_their_place_are_reported() {
    let it = furnished();
    let (folder, pinned, today) = (it.folder, it.pinned, it.today);
    let found = after(|it| {
        let space = &mut it.ws.spaces[0];
        space.pinned.clear();
        space.today.push(folder.into());
    });
    assert_eq!(found, [FolderInToday(folder), NeedlessHome(pinned)]);
    let home = |it: &mut Furnished, tab, home: Option<String>| {
        it.ws.tabs.get_mut(&tab).unwrap().home_url = home;
    };
    let found = after(|it| home(it, pinned, None));
    assert_eq!(found, [MissingHome(pinned)]);
    let found = after(|it| home(it, today, Some("https://a.test/".into())));
    assert_eq!(found, [NeedlessHome(today)]);
}

#[test]
fn a_folder_nested_too_deep_is_reported() {
    let found = after(|it| {
        let mut parent = it.folder;
        for id in (GHOST..).map(FolderId).take(MAX_FOLDER_DEPTH) {
            let child = Folder {
                id,
                children: Vec::new(),
                ..it.ws.folders[&parent].clone()
            };
            it.ws.folders.insert(id, child);
            let folder = it.ws.folders.get_mut(&parent).unwrap();
            folder.children.push(id.into());
            parent = id;
        }
    });
    let last = FolderId(GHOST + MAX_FOLDER_DEPTH as u64 - 1);
    assert_eq!(found, [FolderTooDeep(last)]);
}

#[test]
fn too_many_favourites_or_panes_are_reported() {
    let it = furnished();
    let found = after(|it| {
        for id in (GHOST..).map(TabId).take(MAX_FAVORITES + 1) {
            let tab = Tab {
                id,
                ..it.ws.tabs[&it.pinned].clone()
            };
            it.ws.tabs.insert(id, tab);
            it.ws.profiles[0].favorites.push(id);
        }
    });
    assert_eq!(found, [TooManyFavorites(it.profile)]);
    let found = after(|it| {
        let split = it.ws.splits.get_mut(&it.split).unwrap();
        it.ws.spaces[0].today.push(split.panes.remove(1).into());
        split.ratios = vec![1.0];
    });
    assert_eq!(found, [PaneCount(it.split)]);
}

#[test]
fn a_split_whose_sizes_do_not_fit_its_panes_is_reported() {
    let split = furnished().split;
    let sizes =
        |ratios: &[f32]| after(|it| it.ws.splits.get_mut(&split).unwrap().ratios = ratios.to_vec());
    assert_eq!(sizes(&[0.4, 0.3, 0.3]), [PaneSizes(split)]);
    assert_eq!(sizes(&[0.5, 0.9]), [PaneSizes(split)]);
}

#[test]
fn a_disorder_of_the_archive_is_reported() {
    let it = furnished();
    let archived = it.archived;
    let entry = it.ws.archive[0].clone();
    let same = entry.clone();
    assert_eq!(
        after(|it| it.ws.archive.push(same)),
        [RepeatedInArchive(archived)]
    );
    let later = ArchivedTab {
        tab: Tab {
            id: TabId(GHOST),
            ..entry.tab.clone()
        },
        archived_at: entry.archived_at.plus(1),
        ..entry.clone()
    };
    assert_eq!(after(|it| it.ws.archive.push(later)), [ArchiveOutOfOrder]);
    let too_many = (0..MAX_ARCHIVE as u64).map(|index| ArchivedTab {
        tab: Tab {
            id: TabId(GHOST + index),
            ..entry.tab.clone()
        },
        ..entry.clone()
    });
    assert_eq!(after(|it| it.ws.archive.extend(too_many)), [ArchiveTooLong]);
}

#[test]
fn entries_remembered_without_a_feed_are_reported() {
    let folder = furnished().folder;
    let found = after(|it| {
        it.ws.delivered.insert(folder, BTreeSet::new());
    });
    assert_eq!(found, [EntriesWithoutFeed(folder)]);
}
