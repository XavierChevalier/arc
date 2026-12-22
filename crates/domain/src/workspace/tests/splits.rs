use super::*;

fn panes(world: &World, split: SplitId) -> Vec<TabId> {
    world.ws.split(split).unwrap().panes.clone()
}

fn sizes(world: &World, split: SplitId) -> Vec<i32> {
    let ratios = &world.ws.split(split).unwrap().ratios;
    ratios.iter().map(|r| (r * 100.0).round() as i32).collect()
}

#[test]
fn a_split_takes_the_place_of_its_target() {
    let mut world = World::new();
    let [a, b, c] = world.tabs(world.today());
    let split = world
        .ws
        .split_with(&mut world.ids, b, a, SplitSide::Right)
        .unwrap();
    assert_eq!(world.today_items(), [split.into(), c.into()]);
    assert_eq!(panes(&world, split), [b, a]);
    assert_eq!(sizes(&world, split), [50, 50]);
}

#[test]
fn the_side_decides_the_axis_and_the_order() {
    for (side, axis, is_first) in [
        (SplitSide::Left, SplitAxis::Row, true),
        (SplitSide::Right, SplitAxis::Row, false),
        (SplitSide::Top, SplitAxis::Column, true),
        (SplitSide::Bottom, SplitAxis::Column, false),
    ] {
        let mut world = World::new();
        let [target, dropped] = world.tabs(world.today());
        let split = world
            .ws
            .split_with(&mut world.ids, target, dropped, side)
            .unwrap();
        assert_eq!(world.ws.split(split).unwrap().axis, axis);
        assert_eq!(panes(&world, split)[0] == dropped, is_first);
    }
}

#[test]
fn a_tab_joining_a_pinned_split_gets_a_home() {
    let mut world = World::new();
    let pinned = world.tab(world.pinned());
    let today = world.tab(world.today());
    world.split(&[pinned, today]);
    assert!(world.home_of(today).is_some());
}

#[test]
fn a_tab_dropped_on_a_pane_lands_next_to_it() {
    let mut world = World::new();
    let [a, b, c] = world.tabs(world.today());
    let split = world.split(&[a, b]);
    let same = world
        .ws
        .split_with(&mut world.ids, a, c, SplitSide::Right)
        .unwrap();
    assert_eq!(same, split);
    assert_eq!(panes(&world, split), [a, c, b]);
    assert_eq!(sizes(&world, split), [33, 33, 33]);
}

#[test]
fn a_tab_dropped_on_a_split_goes_to_that_end_and_turns_it_if_needed() {
    let mut world = World::new();
    let [a, b, c] = world.tabs(world.today());
    let split = world.split(&[a, b]);
    world
        .ws
        .split_with(&mut world.ids, split, c, SplitSide::Top)
        .unwrap();
    assert_eq!(panes(&world, split), [c, a, b]);
    assert_eq!(world.ws.split(split).unwrap().axis, SplitAxis::Column);
}

#[test]
fn a_pane_dropped_on_another_of_the_same_split_changes_place() {
    let mut world = World::new();
    let [a, b, c] = world.tabs(world.today());
    let split = world.split(&[a, b, c]);
    world
        .ws
        .split_with(&mut world.ids, a, c, SplitSide::Left)
        .unwrap();
    assert_eq!(panes(&world, split), [c, a, b]);
}

#[test]
fn a_split_is_made_of_different_tabs_that_are_not_favourites() {
    let mut world = World::new();
    let favorite = world.tab(world.favorites());
    let tab = world.tab(world.today());
    let folder = world.folder(world.pinned());
    let mut split = |target: ItemId| {
        world
            .ws
            .split_with(&mut world.ids, target, tab, SplitSide::Left)
            .unwrap_err()
    };
    assert_eq!(split(tab.into()), WorkspaceError::SplitWithItself);
    assert_eq!(split(folder.into()), WorkspaceError::FolderInSplit);
    assert_eq!(
        split(favorite.into()),
        WorkspaceError::FavoritesHoldTabsOnly
    );
}

#[test]
fn a_full_split_refuses_another_tab() {
    let mut world = World::new();
    let tabs: [TabId; MAX_PANES] = world.tabs(world.today());
    let extra = world.tab(world.today());
    let split = world.split(&tabs);
    assert_eq!(
        world.ws.add_pane(split, extra, 0),
        Err(WorkspaceError::SplitFull)
    );
    assert_eq!(world.today_items(), [split.into(), extra.into()]);
}

#[test]
fn a_tab_moves_from_one_split_to_another() {
    let mut world = World::new();
    let [a, b, c, d] = world.tabs(world.today());
    let first = world.split(&[a, b]);
    let second = world.split(&[c, d]);
    world.ws.add_pane(second, a, 1).unwrap();
    assert_eq!(panes(&world, second), [c, a, d]);
    assert_eq!(world.ws.split(first), None);
    assert_eq!(world.today_items(), [b.into(), second.into()]);
}

#[test]
fn a_removed_pane_stands_after_the_split() {
    let mut world = World::new();
    let [a, b, c] = world.tabs(world.today());
    let split = world.split(&[a, b, c]);
    world.ws.remove_pane(a).unwrap();
    assert_eq!(world.today_items(), [split.into(), a.into()]);
    world.ws.remove_pane(b).unwrap();
    assert_eq!(world.today_items(), items(&[c, b, a]));
    assert_eq!(world.ws.remove_pane(b), Err(WorkspaceError::NotInSplit(b)));
}

#[test]
fn separating_a_split_leaves_its_tabs_in_its_place() {
    let mut world = World::new();
    let [a, b, c, d] = world.tabs(world.today());
    let split = world.split(&[b, c]);
    assert_eq!(world.ws.separate(split), Ok(vec![b, c]));
    assert_eq!(world.today_items(), items(&[a, b, c, d]));
}

#[test]
fn dragging_a_divider_resizes_both_neighbours_down_to_a_minimum() {
    let mut world = World::new();
    let tabs: [TabId; 3] = world.tabs(world.today());
    let split = world.split(&tabs);
    world.ws.set_ratios(split, &[1.0, 1.0, 2.0]).unwrap();
    assert_eq!(sizes(&world, split), [25, 25, 50]);
    world.ws.resize_divider(split, 1, 0.6).unwrap();
    assert_eq!(sizes(&world, split), [25, 35, 40]);
    world.ws.resize_divider(split, 0, 0.0).unwrap();
    assert_eq!(sizes(&world, split), [15, 45, 40]);
}

#[test]
fn sizes_that_make_no_sense_are_refused() {
    let mut world = World::new();
    let tabs: [TabId; 2] = world.tabs(world.today());
    let split = world.split(&tabs);
    let refused = Err(WorkspaceError::InvalidRatios);
    for ratios in [&[1.0][..], &[1.0, 1.0, 1.0], &[1.0, f32::NAN], &[1.0, -1.0]] {
        assert_eq!(world.ws.set_ratios(split, ratios), refused);
    }
    assert_eq!(world.ws.resize_divider(split, 1, 0.5), refused);
    assert_eq!(world.ws.resize_divider(split, 0, f32::NAN), refused);
}

#[test]
fn a_split_turns_from_a_row_to_a_column_and_back() {
    let mut world = World::new();
    let tabs: [TabId; 2] = world.tabs(world.today());
    let split = world.split(&tabs);
    assert_eq!(world.ws.toggle_axis(split), Ok(SplitAxis::Column));
    assert_eq!(world.ws.toggle_axis(split), Ok(SplitAxis::Row));
}

#[test]
fn a_moved_pane_keeps_its_size_and_swapped_tabs_do_not() {
    let mut world = World::new();
    let [a, b, c] = world.tabs(world.today());
    let split = world.split(&[a, b, c]);
    world.ws.set_ratios(split, &[0.2, 0.3, 0.5]).unwrap();
    world.ws.move_pane(a, 2).unwrap();
    assert_eq!(panes(&world, split), [b, a, c]);
    assert_eq!(sizes(&world, split), [30, 20, 50]);
    world.ws.swap_panes(b, c).unwrap();
    assert_eq!(panes(&world, split), [c, a, b]);
    assert_eq!(sizes(&world, split), [30, 20, 50]);
}

#[test]
fn only_tabs_of_the_same_split_can_be_swapped() {
    let mut world = World::new();
    let [a, b, c, d] = world.tabs(world.today());
    world.split(&[a, b]);
    world.split(&[c, d]);
    assert_eq!(
        world.ws.swap_panes(a, c),
        Err(WorkspaceError::NotInSplit(c))
    );
}
