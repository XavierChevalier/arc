use super::*;

fn row(item: impl Into<ItemId>, depth: usize, section: Section) -> Row {
    Row {
        item: item.into(),
        depth,
        section,
    }
}

#[test]
fn items_are_listed_from_top_to_bottom_folders_before_their_content() {
    let mut world = World::new();
    let today = world.tab(world.today());
    let folder = world.folder(world.pinned());
    let nested = world.tab(inside(folder));
    let last = world.tab(world.pinned());
    world.ws.set_collapsed(folder, true).unwrap();
    assert_eq!(
        world.ws.items_of(world.space),
        [folder.into(), nested.into(), last.into(), today.into()]
    );
    assert_eq!(world.ws.items_of(SpaceId(999)), []);
}

#[test]
fn a_collapsed_folder_hides_its_content() {
    let mut world = World::new();
    let outer = world.folder(world.pinned());
    let inner = world.folder(inside(outer));
    let deep = world.tab(inside(inner));
    let today = world.tab(world.today());
    let rows = [
        row(outer, 0, Section::Pinned),
        row(inner, 1, Section::Pinned),
        row(deep, 2, Section::Pinned),
        row(today, 0, Section::Today),
    ];
    assert_eq!(world.ws.visible_rows(world.space, None), rows);
    world.ws.set_collapsed(inner, true).unwrap();
    assert_eq!(
        world.ws.visible_rows(world.space, None),
        [rows[0], rows[1], rows[3]]
    );
}

#[test]
fn the_active_tab_shows_right_under_the_collapsed_folder_that_holds_it() {
    let mut world = World::new();
    let outer = world.folder(world.pinned());
    let inner = world.folder(inside(outer));
    let [a, b, hidden] = world.tabs(inside(inner));
    let split = world.split(&[a, b]);
    world.ws.set_collapsed(outer, true).unwrap();
    assert_eq!(
        world.ws.visible_rows(world.space, Some(b)),
        [
            row(outer, 0, Section::Pinned),
            row(split, 1, Section::Pinned)
        ]
    );
    assert_eq!(
        world.ws.visible_rows(world.space, Some(hidden))[1].item,
        hidden.into()
    );
}

#[test]
fn next_and_previous_go_through_what_is_shown_and_wrap_around() {
    let mut world = World::new();
    let favorite = world.tab(world.favorites());
    let folder = world.folder(world.pinned());
    world.tab(inside(folder));
    world.ws.set_collapsed(folder, true).unwrap();
    let [a, b, c] = world.tabs(world.today());
    let split = world.split(&[a, b]);

    let next = |from| world.ws.next_tab(world.space, from).unwrap();
    assert_eq!(next(Some(favorite)), split.into());
    assert_eq!(next(Some(a)), c.into());
    assert_eq!(next(Some(c)), favorite.into());
    assert_eq!(next(None), favorite.into());
    let previous = |from| world.ws.previous_tab(world.space, from).unwrap();
    assert_eq!(previous(Some(c)), split.into());
    assert_eq!(previous(Some(favorite)), c.into());
    assert_eq!(previous(None), c.into());
}

#[test]
fn an_empty_space_has_no_next_tab() {
    let world = World::new();
    assert_eq!(world.ws.next_tab(world.space, None), None);
    assert_eq!(world.ws.previous_tab(world.space, None), None);
}

#[test]
fn tabs_are_numbered_from_the_top() {
    let mut world = World::new();
    let today = world.tab(world.today());
    let pinned = world.tab(world.pinned());
    let nth = |index| world.ws.nth_tab(world.space, index, None);
    assert_eq!(nth(0), Some(pinned.into()));
    assert_eq!(nth(1), Some(today.into()));
    assert_eq!(nth(2), None);
}

#[test]
fn the_tabs_of_a_space_are_counted_with_panes_and_folders() {
    let mut world = World::new();
    world.tab(world.favorites());
    let folder = world.folder(world.pinned());
    world.tab(inside(folder));
    let tabs: [TabId; 2] = world.tabs(world.today());
    world.split(&tabs);
    assert_eq!(world.ws.tab_count_of(world.space), 3);
    assert_eq!(world.ws.tab_count(), 4);
}
