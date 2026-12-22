use super::*;

#[test]
fn a_folder_is_created_empty_where_asked() {
    let mut world = World::new();
    let tab = world.tab(world.pinned());
    let folder = world.folder(Destination::Pinned {
        space: world.space,
        index: 0,
    });
    assert_eq!(world.pinned_items(), [folder.into(), tab.into()]);
    assert_eq!(world.ws.tabs_in(folder), []);
}

#[test]
fn a_folder_cannot_be_created_among_favourites_or_items_of_the_day() {
    let mut world = World::new();
    let mut create = |destination| {
        world
            .ws
            .create_folder(&mut world.ids, "Folder", destination)
            .unwrap_err()
    };
    let (today, favorites) = (
        Destination::Today {
            space: world.space,
            index: 0,
        },
        Destination::Favorites {
            profile: world.profile,
            index: 0,
        },
    );
    assert_eq!(create(today), WorkspaceError::FolderInToday);
    assert_eq!(create(favorites), WorkspaceError::FavoritesHoldTabsOnly);
}

#[test]
fn wrapping_items_puts_the_folder_where_the_first_one_was() {
    let mut world = World::new();
    let [a, b, c, d] = world.tabs(world.pinned());
    let today = world.tab(world.today());
    let folder = world
        .ws
        .wrap_in_folder(&mut world.ids, "Folder", &items(&[b, today, d, b]))
        .unwrap();
    assert_eq!(world.pinned_items(), [a.into(), folder.into(), c.into()]);
    assert_eq!(world.ws.tabs_in(folder), [b, today, d]);
    assert!(world.home_of(today).is_some());
}

#[test]
fn wrapping_an_item_of_the_day_pins_the_folder() {
    let mut world = World::new();
    let pinned = world.tab(world.pinned());
    let [a, b] = world.tabs(world.today());
    let folder = world
        .ws
        .wrap_in_folder(&mut world.ids, "Folder", &items(&[b, a]))
        .unwrap();
    assert_eq!(world.pinned_items(), [pinned.into(), folder.into()]);
    assert_eq!(world.ws.tabs_in(folder), [b, a]);
    assert_eq!(world.today_items(), []);
}

#[test]
fn items_selected_with_their_container_follow_it() {
    let mut world = World::new();
    let inner = world.folder(world.pinned());
    let tab = world.tab(inside(inner));
    let [a, b] = world.tabs(world.pinned());
    let split = world.split(&[a, b]);
    let selection = [tab.into(), inner.into(), b.into(), split.into()];
    let folder = world
        .ws
        .wrap_in_folder(&mut world.ids, "Folder", &selection)
        .unwrap();
    assert_eq!(world.pinned_items(), items(&[folder]));
    assert_eq!(
        world.ws.folder(folder).unwrap().children,
        [inner.into(), split.into()]
    );
}

#[test]
fn wrapping_every_pane_of_a_split_puts_the_folder_in_its_place() {
    let mut world = World::new();
    let [before, a, b, after] = world.tabs(world.pinned());
    world.split(&[a, b]);
    let folder = world
        .ws
        .wrap_in_folder(&mut world.ids, "Folder", &items(&[a, b]))
        .unwrap();
    assert_eq!(
        world.pinned_items(),
        [before.into(), folder.into(), after.into()]
    );
    assert_eq!(world.ws.tabs_in(folder), [a, b]);
}

#[test]
fn wrapping_is_refused_when_it_would_nest_too_deep_or_wrap_nothing() {
    let mut world = World::new();
    let mut folder = world.folder(world.pinned());
    let outermost = folder;
    for _ in 1..MAX_FOLDER_DEPTH {
        folder = world.folder(inside(folder));
    }
    let mut wrap = |items: &[ItemId]| {
        world
            .ws
            .wrap_in_folder(&mut world.ids, "Folder", items)
            .unwrap_err()
    };
    assert_eq!(wrap(&[outermost.into()]), WorkspaceError::FolderTooDeep);
    assert_eq!(wrap(&[]), WorkspaceError::NothingToWrap);
}

#[test]
fn a_deleted_folder_can_leave_its_content_in_its_place() {
    let mut world = World::new();
    let [before, after] = world.tabs(world.pinned());
    let folder = world.folder(Destination::Pinned {
        space: world.space,
        index: 1,
    });
    let [a, b] = world.tabs(inside(folder));
    let archived = world
        .ws
        .delete_folder(folder, FolderContent::Keep, world.now)
        .unwrap();
    assert_eq!(archived, []);
    assert_eq!(world.pinned_items(), items(&[before, a, b, after]));
}

#[test]
fn a_deleted_folder_can_take_its_content_to_the_archive() {
    let mut world = World::new();
    let folder = world.folder(world.pinned());
    let inner = world.folder(inside(folder));
    let a = world.tab(inside(inner));
    let b = world.tab(inside(folder));
    let archived = world
        .ws
        .delete_folder(folder, FolderContent::Archive, world.now)
        .unwrap();
    assert_eq!(archived, [a, b]);
    assert_eq!(world.archived(), [a, b]);
    assert!(world.ws.folder(inner).is_none());
}

#[test]
fn the_look_of_a_folder_can_change() {
    let mut world = World::new();
    let folder = world.folder(world.pinned());
    world.ws.set_collapsed(folder, true).unwrap();
    world
        .ws
        .set_folder_icon(folder, Some("book".into()))
        .unwrap();
    let folder = world.ws.folder(folder).unwrap();
    assert!(folder.collapsed);
    assert_eq!(folder.icon.as_deref(), Some("book"));
}
