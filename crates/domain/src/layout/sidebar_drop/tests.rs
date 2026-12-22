use super::*;
use crate::ids::{IdSequence, SpaceId, TabId};
use crate::layout::{GAP, ROW_HEIGHT};
use crate::time::Timestamp;
use crate::workspace::{Tab, Workspace, WorkspaceError};
use proptest::prelude::*;

const SPACE: SpaceId = SpaceId(1);
const PROFILE: ProfileId = ProfileId(2);
const FOLDER: FolderId = FolderId(3);
const DRAGGED: ItemId = ItemId::Tab(TabId(99));

const fn pinned(index: usize) -> Destination {
    Destination::Pinned {
        space: SPACE,
        index,
    }
}

const fn today(index: usize) -> Destination {
    Destination::Today {
        space: SPACE,
        index,
    }
}

const fn in_folder(index: usize) -> Destination {
    Destination::Folder {
        folder: FOLDER,
        index,
    }
}

/// Rows of 34 px without gaps, 200 px wide.
fn stack(rows: &[(f32, RowKind)]) -> Vec<SidebarRow> {
    rows.iter()
        .enumerate()
        .map(|(index, (indent, kind))| SidebarRow {
            rect: Rect::new(
                *indent,
                index as f32 * ROW_HEIGHT,
                200.0 - indent,
                ROW_HEIGHT,
            ),
            kind: *kind,
        })
        .collect()
}

/// A pinned tab, an open folder of two tabs, the label of the day, a tab of the day.
fn sidebar() -> Vec<SidebarRow> {
    stack(&[
        (0.0, RowKind::Item { place: pinned(0) }),
        (0.0, folder(true, 2)),
        (
            14.0,
            RowKind::Item {
                place: in_folder(0),
            },
        ),
        (
            14.0,
            RowKind::Item {
                place: in_folder(1),
            },
        ),
        (0.0, RowKind::Label(Container::Today(SPACE))),
        (0.0, RowKind::Item { place: today(0) }),
    ])
}

fn folder(open: bool, len: usize) -> RowKind {
    RowKind::Folder {
        folder: FOLDER,
        place: pinned(1),
        open,
        len,
    }
}

/// Drops at a height counted in rows: 1.5 is the middle of the second one.
fn drop_at(rows: &[SidebarRow], dragged: ItemId, x: f32, row: f32) -> Option<SidebarDrop> {
    let zones = SidebarZones {
        favorites: None,
        rows,
    };
    sidebar_drop(&zones, dragged, Point::new(x, row * ROW_HEIGHT))
}

fn destination(x: f32, row: f32) -> Destination {
    drop_at(&sidebar(), DRAGGED, x, row).unwrap().destination
}

#[test]
fn each_half_of_a_row_is_a_position() {
    assert_eq!(destination(50.0, 0.2), pinned(0));
    assert_eq!(destination(50.0, 0.8), pinned(1));
    assert_eq!(destination(50.0, 5.2), today(0));
    assert_eq!(destination(50.0, 5.8), today(1));
}

#[test]
fn after_a_row_and_before_the_next_one_draw_the_same_line() {
    let line = |row| drop_at(&sidebar(), DRAGGED, 50.0, row).unwrap().indicator;
    assert_eq!(line(0.8), line(1.1));
    assert_eq!(line(0.8), Indicator::Line(Rect::new(0.0, 33.0, 200.0, 2.0)));
}

#[test]
fn the_middle_of_a_folder_takes_the_item_in() {
    let drop = drop_at(&sidebar(), DRAGGED, 50.0, 1.5).unwrap();
    assert_eq!(drop.destination, in_folder(2));
    assert_eq!(drop.indicator, Indicator::Into(sidebar()[1].rect));
}

#[test]
fn the_edges_of_a_folder_mean_next_to_it() {
    assert_eq!(destination(50.0, 1.1), pinned(1));
    let closed = stack(&[(0.0, folder(false, 2))]);
    let below = drop_at(&closed, DRAGGED, 50.0, 0.9).unwrap();
    assert_eq!(below.destination, pinned(2));
}

#[test]
fn right_below_an_open_folder_is_its_first_position() {
    let drop = drop_at(&sidebar(), DRAGGED, 50.0, 1.9).unwrap();
    assert_eq!(drop.destination, in_folder(0));
    assert_eq!(
        drop.indicator,
        Indicator::Line(Rect::new(14.0, 67.0, 186.0, 2.0))
    );
}

#[test]
fn below_the_last_item_of_a_folder_the_pointer_chooses_the_level() {
    assert_eq!(destination(50.0, 3.9), in_folder(2));
    assert_eq!(destination(5.0, 3.9), pinned(2));
    assert_eq!(destination(5.0, 2.9), in_folder(1), "not the last item");
}

#[test]
fn a_label_belongs_to_both_lists_around_it() {
    assert_eq!(destination(50.0, 4.8), today(0));
    assert_eq!(destination(5.0, 4.2), pinned(2));
}

#[test]
fn an_empty_list_accepts_a_first_item_through_its_label() {
    let rows = stack(&[
        (0.0, RowKind::Label(Container::Pinned(SPACE))),
        (0.0, RowKind::Label(Container::Today(SPACE))),
    ]);
    let at = |row| drop_at(&rows, DRAGGED, 50.0, row).unwrap().destination;
    assert_eq!(at(0.1), pinned(0));
    assert_eq!(at(1.1), pinned(0));
    assert_eq!(at(1.9), today(0));
    assert_eq!(at(9.0), today(0));
}

#[test]
fn a_folder_goes_neither_into_itself_nor_into_the_day() {
    let at = |row| drop_at(&sidebar(), FOLDER.into(), 50.0, row);
    assert_eq!(at(1.5), None);
    assert_eq!(at(2.5), None);
    assert_eq!(at(5.5), None);
    assert!(at(0.2).is_some());
}

#[test]
fn a_folder_finds_its_way_among_folders_that_are_not_what_they_should_be() {
    let (outer, lost) = (FolderId(5), FolderId(6));
    let into = |parent| {
        let place = Destination::Folder {
            folder: parent,
            index: 0,
        };
        let row = |folder| RowKind::Folder {
            folder,
            place,
            open: false,
            len: 0,
        };
        let rows = stack(&[(0.0, row(outer))]);
        drop_at(&rows, FOLDER.into(), 50.0, 0.5).map(|drop| drop.destination)
    };
    let inside = Destination::Folder {
        folder: outer,
        index: 0,
    };
    assert_eq!(into(lost), Some(inside), "its own parent has no row");
    assert_eq!(into(outer), None, "it is in itself");
}

#[test]
fn without_rows_there_is_nowhere_to_drop() {
    assert_eq!(drop_at(&[], DRAGGED, 0.0, 0.0), None);
}

fn favorites(items: &[ItemId]) -> SidebarZones<'_> {
    SidebarZones {
        favorites: Some(FavoritesZone {
            profile: PROFILE,
            area: Rect::new(0.0, 0.0, 200.0, 200.0),
            grid: FavoritesGrid::new(Point::new(0.0, 0.0), 200.0, items.len()),
            items,
        }),
        rows: &[],
    }
}

#[test]
fn a_tab_is_dropped_between_two_favourites() {
    let items = [1, 2, 3].map(|id| ItemId::Tab(TabId(id)));
    let drop = sidebar_drop(&favorites(&items), DRAGGED, Point::new(60.0, 20.0)).unwrap();
    assert_eq!(
        drop.destination,
        Destination::Favorites {
            profile: PROFILE,
            index: 1
        }
    );
    let expected = 44.0 + GAP / 2.0 - 1.0;
    assert_eq!(
        drop.indicator,
        Indicator::Line(Rect::new(expected, 0.0, 2.0, 44.0))
    );
}

#[test]
fn the_first_favourite_is_dropped_into_the_whole_area() {
    let drop = sidebar_drop(&favorites(&[]), DRAGGED, Point::new(60.0, 20.0)).unwrap();
    assert!(matches!(drop.indicator, Indicator::Into(_)));
}

#[test]
fn favourites_refuse_folders_and_one_tab_too_many() {
    let full: Vec<_> = (0..MAX_FAVORITES as u64)
        .map(|id| ItemId::Tab(TabId(id)))
        .collect();
    let at = |items: &[ItemId], dragged| {
        sidebar_drop(&favorites(items), dragged, Point::new(60.0, 20.0)).is_some()
    };
    assert!(!at(&full, DRAGGED));
    assert!(at(&full, full[3]), "reordering needs no room");
    assert!(!at(&full[..2], FOLDER.into()));
}

/// Builds a workspace by dropping items at random, then lists its rows as the sidebar would.
fn populated(moves: &[(usize, usize)]) -> (Workspace, SpaceId) {
    let mut ids = IdSequence::default();
    let mut workspace = Workspace::new_default(&mut ids, "Me", "Home");
    let space = workspace.spaces()[0].id;
    let mut items: Vec<ItemId> = Vec::new();
    for index in 0..4 {
        let place = Destination::Pinned { space, index };
        let folder = workspace.create_folder(&mut ids, "Folder", place).unwrap();
        items.push(folder.into());
        let tab = Tab::new(ids.allocate(), "https://example.org", Timestamp(0));
        items.push(tab.id.into());
        let place = Destination::Today { space, index };
        workspace.insert_tab(tab, place).unwrap();
    }
    for (item, target) in moves {
        let (item, target) = (items[item % 8], items[target % 8]);
        if let ItemId::Folder(folder) = target {
            // Refusals are fine: only the variety of the result matters.
            let _ = workspace.move_item(item, Destination::Folder { folder, index: 0 });
        }
    }
    (workspace, space)
}

fn shown_rows(workspace: &Workspace, space: SpaceId) -> (Vec<SidebarRow>, Vec<ItemId>) {
    let rows = workspace.visible_rows(space, None);
    let mut kinds = Vec::new();
    for container in [Container::Pinned(space), Container::Today(space)] {
        kinds.push((0.0, RowKind::Label(container)));
        for row in &rows {
            let location = workspace.locate(row.item).unwrap();
            let same_section =
                location.section.is_kept() == matches!(container, Container::Pinned(_));
            if !same_section {
                continue;
            }
            let place = location.container.at(location.index).unwrap();
            let kind = match row.item {
                ItemId::Folder(folder) => {
                    let content = workspace.folder(folder).unwrap();
                    RowKind::Folder {
                        folder,
                        place,
                        open: !content.collapsed,
                        len: content.children.len(),
                    }
                }
                _ => RowKind::Item { place },
            };
            kinds.push((row.depth as f32 * FOLDER_INDENT, kind));
        }
    }
    (
        stack(&kinds),
        rows.into_iter().map(|row| row.item).collect(),
    )
}

proptest! {
    #[test]
    fn the_workspace_accepts_every_drop_that_is_offered(
        moves in prop::collection::vec((0_usize..8, 0_usize..8), 0..12),
        dragged in 0_usize..8,
        x in 0.0_f32..200.0,
        y in -50.0_f32..500.0,
    ) {
        let (mut workspace, space) = populated(&moves);
        let (rows, items) = shown_rows(&workspace, space);
        let dragged = items[dragged % items.len()];
        let zones = SidebarZones { favorites: None, rows: &rows };
        if let Some(drop) = sidebar_drop(&zones, dragged, Point::new(x, y)) {
            let answer = workspace.move_item(dragged, drop.destination);
            prop_assert!(
                matches!(answer, Ok(()) | Err(WorkspaceError::FolderTooDeep)),
                "{dragged:?} to {drop:?}: {answer:?}"
            );
        }
    }
}
