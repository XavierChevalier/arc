use super::*;
use crate::feeds::FeedEntry;

fn feed(url: &str) -> FeedSource {
    FeedSource {
        url: url.into(),
        refresh_minutes: 30,
    }
}

fn entries(names: &[&str]) -> Vec<FeedEntry> {
    names
        .iter()
        .map(|name| FeedEntry {
            title: (*name).into(),
            url: format!("https://news.test/{name}"),
        })
        .collect()
}

fn live_folder(world: &mut World) -> FolderId {
    let folder = world.folder(world.pinned());
    let source = feed("https://news.test/feed");
    world.ws.set_feed(folder, Some(source)).unwrap();
    folder
}

fn sync(world: &mut World, folder: FolderId, names: &[&str]) -> FeedSync {
    let now = world.later(MINUTE);
    world
        .ws
        .sync_live_folder(&mut world.ids, folder, &entries(names), now)
        .unwrap()
}

fn titles(world: &World, folder: FolderId) -> Vec<String> {
    let tabs = world.ws.tabs_in(folder).into_iter();
    tabs.map(|tab| world.ws.display_title(tab).unwrap().into_owned())
        .collect()
}

#[test]
fn new_entries_go_on_top_in_the_order_of_the_feed() {
    let mut world = World::new();
    let folder = live_folder(&mut world);
    sync(&mut world, folder, &["b", "a"]);
    let changes = sync(&mut world, folder, &["d", "c", "b", "a"]);
    assert_eq!(titles(&world, folder), ["d", "c", "b", "a"]);
    assert_eq!(changes.added.len(), 2);
    assert_eq!(changes.removed, []);
}

#[test]
fn an_entry_that_left_the_feed_goes_away_unless_the_user_used_it() {
    let mut world = World::new();
    let folder = live_folder(&mut world);
    let added = sync(
        &mut world,
        folder,
        &["read", "named", "followed", "ignored"],
    )
    .added;
    let now = world.later(MINUTE);
    world.ws.touch(added[0], now).unwrap();
    world.ws.rename(added[1], "keep me").unwrap();
    world
        .ws
        .set_url(added[2], "https://news.test/more")
        .unwrap();
    let changes = sync(&mut world, folder, &["new"]);
    assert_eq!(changes.removed, [added[3]]);
    assert_eq!(
        titles(&world, folder),
        ["new", "read", "keep me", "followed"]
    );
}

#[test]
fn an_entry_the_user_removed_does_not_come_back() {
    let mut world = World::new();
    let folder = live_folder(&mut world);
    let added = sync(&mut world, folder, &["a", "b"]).added;
    world.ws.remove(added[0]).unwrap();
    assert_eq!(sync(&mut world, folder, &["a", "b"]), FeedSync::default());
    assert_eq!(titles(&world, folder), ["b"]);
}

#[test]
fn an_entry_moved_out_of_the_folder_stays_where_the_user_put_it() {
    let mut world = World::new();
    let folder = live_folder(&mut world);
    let added = sync(&mut world, folder, &["a"]).added;
    world.ws.move_item(added[0], world.pinned()).unwrap();
    assert_eq!(sync(&mut world, folder, &[]), FeedSync::default());
    assert_eq!(world.pinned_items(), [folder.into(), added[0].into()]);
}

#[test]
fn tabs_the_user_added_are_left_alone() {
    let mut world = World::new();
    let folder = live_folder(&mut world);
    let own = world.tab(inside(folder));
    sync(&mut world, folder, &["a"]);
    sync(&mut world, folder, &[]);
    assert_eq!(world.ws.tabs_in(folder), [own]);
}

#[test]
fn an_entry_listed_twice_gives_one_tab() {
    let mut world = World::new();
    let folder = live_folder(&mut world);
    sync(&mut world, folder, &["a", "a"]);
    assert_eq!(titles(&world, folder), ["a"]);
}

#[test]
fn changing_the_feed_starts_afresh() {
    let mut world = World::new();
    let folder = live_folder(&mut world);
    let added = sync(&mut world, folder, &["a"]).added;
    world.ws.remove(added[0]).unwrap();
    let source = feed("https://other.test/feed");
    world.ws.set_feed(folder, Some(source)).unwrap();
    assert_eq!(sync(&mut world, folder, &["a"]).added.len(), 1);
}

#[test]
fn an_ordinary_folder_cannot_be_refreshed() {
    let mut world = World::new();
    let folder = live_folder(&mut world);
    sync(&mut world, folder, &["a"]);
    world.ws.set_feed(folder, None).unwrap();
    assert_eq!(
        world
            .ws
            .sync_live_folder(&mut world.ids, folder, &[], world.now),
        Err(WorkspaceError::NoFeed(folder))
    );
    assert_eq!(titles(&world, folder), ["a"]);
}

#[test]
fn a_tab_the_user_added_stays_even_if_the_feed_listed_its_address_for_a_while() {
    let mut world = World::new();
    let folder = live_folder(&mut world);
    let own = Tab::new(world.ids.allocate(), "https://news.test/a", world.now);
    let id = own.id;
    world.ws.insert_tab(own, inside(folder)).unwrap();
    assert_eq!(sync(&mut world, folder, &["a"]), FeedSync::default());
    assert_eq!(sync(&mut world, folder, &[]), FeedSync::default());
    assert_eq!(world.ws.tabs_in(folder), [id]);
}

#[test]
fn the_copy_of_a_live_folder_remembers_what_was_removed() {
    let mut world = World::new();
    let folder = live_folder(&mut world);
    let added = sync(&mut world, folder, &["a"]).added;
    world.ws.remove(added[0]).unwrap();
    let copy = world
        .ws
        .duplicate(folder, &mut world.ids, world.now)
        .unwrap();
    let ItemId::Folder(copy) = copy else {
        panic!("expected a folder");
    };
    assert_eq!(sync(&mut world, copy, &["a"]), FeedSync::default());
}
