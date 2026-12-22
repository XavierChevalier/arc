use super::*;

/// Archives a row, and tells what left.
fn put_away(world: &mut World, row: impl Into<ItemId>) -> Vec<Departed> {
    let before = world.ws.clone();
    let reason = ArchiveReason::Closed;
    world.ws.archive_item(row, reason, world.now).unwrap();
    world.ws.departed_since(&before)
}

fn bring_back(world: &mut World, rows: &[Departed]) {
    world.ws.bring_back(rows, world.space, world.now).unwrap();
    assert_eq!(world.ws.violations(), []);
}

#[test]
fn a_split_comes_back_whole_in_its_place() {
    let mut world = World::new();
    let [above, a, b, below] = world.tabs(world.today());
    let split = world.split(&[a, b]);
    world.ws.set_ratios(split, &[0.7, 0.3]).unwrap();
    world.ws.toggle_axis(split).unwrap();
    world.ws.rename(split, "Trip").unwrap();
    let before = world.ws.split(split).cloned();
    let rows = put_away(&mut world, split);
    bring_back(&mut world, &rows);
    assert_eq!(
        world.today_items(),
        [above.into(), split.into(), below.into()]
    );
    assert_eq!(world.ws.split(split).cloned(), before);
    assert_eq!(world.archived(), []);
}

#[test]
fn kept_tabs_come_back_with_their_home() {
    let mut world = World::new();
    let [a, b] = world.tabs(world.pinned());
    let split = world.split(&[a, b]);
    let home = world.home_of(b).unwrap().to_owned();
    world.ws.set_url(b, "https://elsewhere.test/").unwrap();
    let rows = put_away(&mut world, split);
    bring_back(&mut world, &rows);
    assert_eq!(world.pinned_items(), items(&[split]));
    assert_eq!(world.home_of(b), Some(home.as_str()));
}

#[test]
fn a_folder_comes_back_with_all_it_held() {
    let mut world = World::new();
    let outer = world.folder(world.pinned());
    let inner = world.folder(inside(outer));
    let [a, b, c] = world.tabs(inside(inner));
    let split = world.split(&[b, c]);
    let before = world.ws.clone();
    let rows = put_away(&mut world, outer);
    assert_eq!(world.pinned_items(), []);
    bring_back(&mut world, &rows);
    assert_eq!(world.ws.tabs_in(outer), [a, b, c]);
    assert_eq!(world.ws.folder(inner), before.folder(inner));
    assert_eq!(world.ws.split(split), before.split(split));
}

#[test]
fn a_row_returns_below_its_neighbour_even_if_the_list_changed() {
    let mut world = World::new();
    let [a, b, c] = world.tabs(world.today());
    let rows = put_away(&mut world, b);
    let top = Destination::Today {
        space: world.space,
        index: 0,
    };
    let new = world.tab(top);
    bring_back(&mut world, &rows);
    assert_eq!(world.today_items(), items(&[new, a, b, c]));
}

#[test]
fn rows_whose_place_is_gone_return_in_order_at_the_top_of_their_space() {
    let mut world = World::new();
    let below = world.tab(world.today());
    let folder = world.folder(world.pinned());
    let [a, b] = world.tabs(inside(folder));
    let before = world.ws.clone();
    for tab in [a, b] {
        let reason = ArchiveReason::Closed;
        world.ws.archive_item(tab, reason, world.now).unwrap();
    }
    let rows = world.ws.departed_since(&before);
    world.ws.remove(folder).unwrap();
    bring_back(&mut world, &rows);
    assert_eq!(world.today_items(), items(&[a, b, below]));
    assert_eq!(world.home_of(a), None);
}

#[test]
fn a_folder_whose_space_is_gone_returns_among_the_pinned_items_of_another() {
    let mut world = World::new();
    let shown = world.other_space(world.profile);
    let folder = world.folder(world.pinned());
    let tab = world.tab(inside(folder));
    let rows = put_away(&mut world, folder);
    world.ws.delete_space(world.space, world.now).unwrap();
    world.ws.bring_back(&rows, shown, world.now).unwrap();
    assert_eq!(world.ws.space(shown).unwrap().pinned, items(&[folder]));
    assert_eq!(world.ws.tabs_in(folder), [tab]);
}

#[test]
fn a_split_comes_back_with_the_panes_that_are_left() {
    let mut world = World::new();
    let [a, b, c] = world.tabs(world.today());
    let split = world.split(&[a, b, c]);
    let rows = put_away(&mut world, split);
    world.ws.remove_from_archive(b).unwrap();
    bring_back(&mut world, &rows);
    assert_eq!(world.ws.tabs_in(split), [a, c]);
}

#[test]
fn the_last_pane_of_a_split_comes_back_alone() {
    let mut world = World::new();
    let [a, b] = world.tabs(world.today());
    let split = world.split(&[a, b]);
    let rows = put_away(&mut world, split);
    world.ws.remove_from_archive(a).unwrap();
    bring_back(&mut world, &rows);
    assert_eq!(world.today_items(), items(&[b]));
}

#[test]
fn a_pane_returns_to_its_split() {
    let mut world = World::new();
    let [a, b, c] = world.tabs(world.today());
    let split = world.split(&[a, b, c]);
    let rows = put_away(&mut world, b);
    bring_back(&mut world, &rows);
    assert_eq!(world.ws.tabs_in(split), [a, b, c]);
}

#[test]
fn a_tab_the_user_restored_stays_where_it_is() {
    let mut world = World::new();
    let [a, b] = world.tabs(world.today());
    let rows = put_away(&mut world, a);
    world.ws.restore(a, world.space, world.now).unwrap();
    world.ws.move_item(a, world.pinned()).unwrap();
    bring_back(&mut world, &rows);
    assert_eq!(world.pinned_items(), items(&[a]));
    assert_eq!(world.today_items(), items(&[b]));
}

#[test]
fn nothing_comes_back_in_a_space_that_does_not_exist() {
    let mut world = World::new();
    let tab = world.tab(world.today());
    let rows = put_away(&mut world, tab);
    let unknown = SpaceId(999);
    assert_eq!(
        world.ws.bring_back(&rows, unknown, world.now),
        Err(WorkspaceError::UnknownSpace(unknown))
    );
    assert_eq!(world.archived(), [tab]);
}
