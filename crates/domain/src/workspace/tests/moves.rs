use super::*;

#[test]
fn moving_down_a_list_counts_positions_before_the_move() {
    let mut world = World::new();
    let [a, b, c] = world.tabs(world.today());
    let to = |index| Destination::Today {
        space: world.space,
        index,
    };
    world.ws.move_item(a, to(2)).unwrap();
    assert_eq!(world.today_items(), items(&[b, a, c]));
    world.ws.move_item(c, to(0)).unwrap();
    assert_eq!(world.today_items(), items(&[c, b, a]));
    world.ws.move_item(b, to(1)).unwrap();
    assert_eq!(world.today_items(), items(&[c, b, a]));
    world.ws.move_item(c, to(END)).unwrap();
    assert_eq!(world.today_items(), items(&[b, a, c]));
}

#[test]
fn pinning_sets_the_home_and_unpinning_clears_it() {
    let mut world = World::new();
    let tab = world.tab(world.today());
    let url = world.ws.tab(tab).unwrap().url.clone();
    world.ws.move_item(tab, world.pinned()).unwrap();
    assert_eq!(world.home_of(tab), Some(url.as_str()));
    world.ws.move_item(tab, world.today()).unwrap();
    assert_eq!(world.home_of(tab), None);
}

#[test]
fn a_tab_keeps_its_home_from_pinned_to_favourite() {
    let mut world = World::new();
    let tab = world.tab(world.pinned());
    let home = world.home_of(tab).unwrap().to_owned();
    world.ws.set_url(tab, "https://elsewhere.test/").unwrap();
    world.ws.move_item(tab, world.favorites()).unwrap();
    assert_eq!(world.home_of(tab), Some(home.as_str()));
}

#[test]
fn pinning_a_split_gives_a_home_to_each_pane() {
    let mut world = World::new();
    let [a, b] = world.tabs(world.today());
    let split = world.split(&[a, b]);
    world.ws.move_item(split, world.pinned()).unwrap();
    assert!(world.home_of(a).is_some() && world.home_of(b).is_some());
    world.ws.move_item(split, world.today()).unwrap();
    assert!(world.home_of(a).is_none() && world.home_of(b).is_none());
}

#[test]
fn favourites_take_tabs_only_and_a_limited_number() {
    let mut world = World::new();
    let tabs: [TabId; MAX_FAVORITES] = world.tabs(world.favorites());
    let [a, b, c] = world.tabs(world.today());
    let split = world.split(&[a, b]);
    let folder = world.folder(world.pinned());
    let tabs_only = Err(WorkspaceError::FavoritesHoldTabsOnly);
    assert_eq!(world.ws.move_item(split, world.favorites()), tabs_only);
    assert_eq!(world.ws.move_item(folder, world.favorites()), tabs_only);
    assert_eq!(
        world.ws.move_item(c, world.favorites()),
        Err(WorkspaceError::FavoritesFull)
    );
    world.ws.move_item(tabs[0], world.favorites()).unwrap();
    assert_eq!(world.favorite_tabs().last(), Some(&tabs[0]));
}

#[test]
fn a_folder_is_refused_among_the_items_of_the_day() {
    let mut world = World::new();
    let folder = world.folder(world.pinned());
    world.tab(inside(folder));
    assert_eq!(
        world.ws.move_item(folder, world.today()),
        Err(WorkspaceError::FolderInToday)
    );
    assert_eq!(world.pinned_items(), items(&[folder]));
}

#[test]
fn a_folder_never_goes_inside_itself() {
    let mut world = World::new();
    let outer = world.folder(world.pinned());
    let inner = world.folder(inside(outer));
    let refused = Err(WorkspaceError::FolderInItself);
    assert_eq!(world.ws.move_item(outer, inside(outer)), refused);
    assert_eq!(world.ws.move_item(outer, inside(inner)), refused);
}

#[test]
fn folders_nest_up_to_a_limit_that_counts_what_they_contain() {
    let mut world = World::new();
    let mut deepest = world.folder(world.pinned());
    for _ in 2..MAX_FOLDER_DEPTH {
        deepest = world.folder(inside(deepest));
    }
    let pair = world.folder(world.pinned());
    let single = world.folder(inside(pair));
    let too_deep = Err(WorkspaceError::FolderTooDeep);
    assert_eq!(world.ws.move_item(pair, inside(deepest)), too_deep);
    assert_eq!(world.ws.move_item(single, inside(deepest)), Ok(()));
    assert_eq!(
        world
            .ws
            .create_folder(&mut world.ids, "Deeper", inside(single)),
        Err(WorkspaceError::FolderTooDeep)
    );
}

#[test]
fn taking_a_tab_out_of_a_split_of_two_leaves_the_other_in_place() {
    let mut world = World::new();
    let [a, b, c, d] = world.tabs(world.today());
    let split = world.split(&[b, c]);
    assert_eq!(world.today_items(), [a.into(), split.into(), d.into()]);
    world.ws.move_item(b, world.today()).unwrap();
    assert_eq!(world.today_items(), items(&[a, c, d, b]));
    assert!(world.ws.split(split).is_none());
}

#[test]
fn an_unknown_destination_is_refused() {
    let mut world = World::new();
    let tab = world.tab(world.today());
    let space = SpaceId(999);
    assert_eq!(
        world
            .ws
            .move_item(tab, Destination::Pinned { space, index: 0 }),
        Err(WorkspaceError::UnknownSpace(space))
    );
    let folder = FolderId(999);
    assert_eq!(
        world.ws.move_item(tab, inside(folder)),
        Err(WorkspaceError::UnknownItem(folder.into()))
    );
}

#[test]
fn toggling_the_pin_goes_to_the_end_of_pinned_then_to_the_top_of_the_day() {
    let mut world = World::new();
    let first = world.tab(world.pinned());
    let [a, b] = world.tabs(world.today());
    world.ws.toggle_pin(b, world.space).unwrap();
    assert_eq!(world.pinned_items(), items(&[first, b]));
    world.ws.toggle_pin(b, world.space).unwrap();
    assert_eq!(world.today_items(), items(&[b, a]));
}

#[test]
fn toggling_the_pin_of_a_pane_takes_its_whole_split() {
    let mut world = World::new();
    let [a, b] = world.tabs(world.today());
    let split = world.split(&[a, b]);
    world.ws.toggle_pin(b, world.space).unwrap();
    assert_eq!(world.pinned_items(), items(&[split]));
}

#[test]
fn an_item_is_pinned_in_its_own_space_whichever_is_shown() {
    let mut world = World::new();
    let other = world.other_space(world.profile);
    let tab = world.tab(world.today());
    world.ws.toggle_pin(tab, other).unwrap();
    assert_eq!(world.pinned_items(), items(&[tab]));
}

#[test]
fn a_favourite_is_pinned_in_the_space_shown() {
    let mut world = World::new();
    let other = world.other_space(world.profile);
    let tab = world.tab(world.favorites());
    world.ws.toggle_pin(tab, other).unwrap();
    assert_eq!(world.ws.space(other).unwrap().pinned, items(&[tab]));
}

#[test]
fn toggling_a_favourite_uses_the_profile_of_the_tab_and_returns_to_the_day() {
    let mut world = World::new();
    let work = world.other_profile();
    let space = world.other_space(work);
    let tab = world.tab(Destination::Today { space, index: 0 });
    world.ws.toggle_favorite(tab, world.space).unwrap();
    assert_eq!(world.ws.profile(work).unwrap().favorites, [tab]);
    world.ws.toggle_favorite(tab, space).unwrap();
    assert_eq!(world.ws.space(space).unwrap().today, items(&[tab]));
}

#[test]
fn an_item_is_located_through_the_folders_and_splits_around_it() {
    let mut world = World::new();
    let folder = world.folder(world.pinned());
    let [a, b] = world.tabs(inside(folder));
    let split = world.split(&[a, b]);
    let location = world.ws.locate(b).unwrap();
    assert_eq!(location.container, Container::Split(split));
    assert_eq!(location.index, 1);
    assert_eq!(location.section, Section::Pinned);
    assert_eq!(location.space, Some(world.space));
    assert_eq!(location.profile, world.profile);

    let favorite = world.tab(world.favorites());
    let location = world.ws.locate(favorite).unwrap();
    assert_eq!(location.space, None);
    assert_eq!(location.profile, world.profile);
}

#[test]
fn putting_items_of_the_day_in_order_moves_no_other() {
    let mut world = World::new();
    let [new, a, b, other, c, pinned] = world.tabs(world.today());
    world.ws.move_item(pinned, world.pinned()).unwrap();
    let order = items(&[c, pinned, b, a]);
    world.ws.reorder_today(world.space, &order).unwrap();
    assert_eq!(world.today_items(), items(&[new, c, b, other, a]));
    assert_eq!(world.pinned_items(), items(&[pinned]));
}
