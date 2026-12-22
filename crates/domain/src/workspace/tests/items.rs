use super::*;

#[test]
fn a_tab_is_inserted_where_asked() {
    let mut world = World::new();
    let [a, b] = world.tabs(world.today());
    let c = world.tab(Destination::Today {
        space: world.space,
        index: 1,
    });
    assert_eq!(world.today_items(), items(&[a, c, b]));
}

#[test]
fn a_preview_becomes_a_tab_under_the_same_id() {
    let mut world = World::new();
    let preview = Tab::new(world.ids.allocate(), "https://a.test/", world.now);
    world.ws.insert_tab(preview.clone(), world.today()).unwrap();
    assert_eq!(world.ws.tab(preview.id), Some(&preview));
}

#[test]
fn a_tab_cannot_be_inserted_twice_even_if_it_was_archived() {
    let mut world = World::new();
    let id = world.tab(world.today());
    let again = world.ws.tab(id).unwrap().clone();
    let duplicate = Err(WorkspaceError::DuplicateTab(id));
    assert_eq!(world.ws.insert_tab(again.clone(), world.today()), duplicate);
    world.ws.close(id, world.now).unwrap();
    assert_eq!(world.ws.insert_tab(again, world.today()), duplicate);
}

#[test]
fn a_tab_inserted_among_kept_items_gets_a_home_and_one_of_the_day_loses_it() {
    let mut world = World::new();
    let pinned = world.tab(world.pinned());
    let expected = world.ws.tab(pinned).unwrap().url.clone();
    assert_eq!(world.home_of(pinned), Some(expected.as_str()));

    let mut tab = Tab::new(world.ids.allocate(), "https://a.test/", world.now);
    tab.home_url = Some("https://b.test/".into());
    let id = tab.id;
    world.ws.insert_tab(tab, world.today()).unwrap();
    assert_eq!(world.home_of(id), None);
}

#[test]
fn removing_a_folder_removes_its_content_without_a_trace() {
    let mut world = World::new();
    let folder = world.folder(world.pinned());
    let tab = world.tab(inside(folder));
    assert_eq!(world.ws.remove(folder), Ok(vec![tab]));
    assert_eq!(world.ws.locate(tab), None);
    assert_eq!(world.archived(), []);
    assert_eq!(world.pinned_items(), []);
}

#[test]
fn an_unknown_item_is_refused() {
    let mut world = World::new();
    let ghost = TabId(999);
    let unknown = WorkspaceError::UnknownItem(ghost.into());
    assert_eq!(world.ws.remove(ghost), Err(unknown));
    assert_eq!(world.ws.rename(ghost, "x"), Err(unknown));
    assert_eq!(world.ws.move_item(ghost, world.today()), Err(unknown));
    assert_eq!(world.ws.close(ghost, world.now), Err(unknown));
}

#[test]
fn a_copy_stands_right_after_the_original() {
    let mut world = World::new();
    let [a, b] = world.tabs(world.today());
    let copy = world.ws.duplicate(a, &mut world.ids, world.now).unwrap();
    assert_eq!(world.today_items(), [a.into(), copy, b.into()]);
    let [copied] = world.ws.tabs_in(copy)[..] else {
        panic!("expected one tab");
    };
    assert_eq!(
        world.ws.tab(copied).unwrap().url,
        world.ws.tab(a).unwrap().url
    );
}

#[test]
fn copying_a_folder_copies_its_content() {
    let mut world = World::new();
    let folder = world.folder(world.pinned());
    let inner = world.folder(inside(folder));
    let panes: [TabId; 2] = world.tabs(inside(inner));
    world.split(&panes);
    let copy = world
        .ws
        .duplicate(folder, &mut world.ids, world.now)
        .unwrap();
    assert_eq!(world.ws.tabs_in(copy).len(), 2);
    assert_eq!(world.ws.tab_count(), 4);
    assert_eq!(world.ws.splits().count(), 2);
    assert_eq!(world.pinned_items(), [folder.into(), copy]);
}

#[test]
fn the_copy_of_a_pane_lands_after_its_split() {
    let mut world = World::new();
    let [a, b] = world.tabs(world.today());
    let split = world.split(&[a, b]);
    let copy = world.ws.duplicate(a, &mut world.ids, world.now).unwrap();
    assert_eq!(world.today_items(), [split.into(), copy]);
}

#[test]
fn a_favourite_cannot_be_copied_once_favourites_are_full() {
    let mut world = World::new();
    let tabs: [TabId; MAX_FAVORITES] = world.tabs(world.favorites());
    assert_eq!(
        world.ws.duplicate(tabs[0], &mut world.ids, world.now),
        Err(WorkspaceError::FavoritesFull)
    );
}

#[test]
fn a_name_wins_over_the_title_which_wins_over_the_address() {
    let mut world = World::new();
    let tab = world.tab(world.today());
    let title = |world: &World| world.ws.display_title(tab).unwrap().into_owned();
    assert_eq!(title(&world), world.ws.tab(tab).unwrap().url);
    world.ws.set_title(tab, "Page").unwrap();
    assert_eq!(title(&world), "Page");
    world.ws.rename(tab, "Mine").unwrap();
    assert_eq!(title(&world), "Mine");
    world.ws.rename(tab, "  ").unwrap();
    assert_eq!(title(&world), "Page");
}

#[test]
fn a_blank_name_or_title_is_never_shown() {
    let mut tab = Tab::new(TabId(1), "https://a.test/", Timestamp(0));
    tab.custom_title = Some(" ".into());
    tab.title = "\t".into();
    assert_eq!(tab.display_title(), "https://a.test/");
}

#[test]
fn a_split_without_a_name_shows_the_titles_of_its_tabs() {
    let mut world = World::new();
    let [a, b] = world.tabs(world.today());
    world.ws.set_title(a, "One").unwrap();
    world.ws.set_title(b, "Two").unwrap();
    let split = world.split(&[a, b]);
    assert_eq!(world.ws.display_title(split).unwrap(), "One · Two");
    world.ws.rename(split, "Both").unwrap();
    assert_eq!(world.ws.display_title(split).unwrap(), "Both");
}

#[test]
fn a_folder_must_keep_a_name() {
    let mut world = World::new();
    let folder = world.folder(world.pinned());
    assert_eq!(world.ws.rename(folder, " "), Err(WorkspaceError::BlankName));
    world.ws.rename(folder, "Recipes").unwrap();
    assert_eq!(world.ws.display_title(folder).unwrap(), "Recipes");
}

#[test]
fn a_page_going_elsewhere_does_not_change_the_home_of_its_tab() {
    let mut world = World::new();
    let tab = world.tab(world.pinned());
    let home = world.home_of(tab).unwrap().to_owned();
    world.ws.set_url(tab, "https://elsewhere.test/").unwrap();
    assert_eq!(world.home_of(tab), Some(home.as_str()));
    assert_eq!(world.ws.reset_home(tab), Ok(home.clone()));
    assert_eq!(world.ws.tab(tab).unwrap().url, home);
}

#[test]
fn the_current_page_can_become_the_home_of_a_kept_tab_only() {
    let mut world = World::new();
    let pinned = world.tab(world.pinned());
    let today = world.tab(world.today());
    world.ws.set_home(pinned, "https://new.test/").unwrap();
    assert_eq!(world.home_of(pinned), Some("https://new.test/"));
    let refused = WorkspaceError::NoHome(today);
    assert_eq!(world.ws.set_home(today, "https://new.test/"), Err(refused));
    assert_eq!(world.ws.reset_home(today), Err(refused));
}

#[test]
fn a_tab_is_away_from_home_when_the_host_or_the_path_changes() {
    let away = |home: &str, url: &str| {
        let mut tab = Tab::new(TabId(1), url, Timestamp(0));
        tab.home_url = Some(home.into());
        tab.is_away_from_home()
    };
    assert!(!away("https://a.test/", "https://a.test/?q=1#top"));
    assert!(!away("https://a.test", "https://www.a.test/"));
    assert!(!away("http://a.test/docs", "https://a.test/docs/"));
    assert!(away("https://a.test/", "https://b.test/"));
    assert!(away("https://a.test/", "https://a.test/docs"));
    assert!(away("https://a.test/", "https://a.test:8443/"));
    assert!(away("not an address", "another one"));
    assert!(!Tab::new(TabId(1), "https://a.test/", Timestamp(0)).is_away_from_home());
}

#[test]
fn looking_at_a_tab_never_makes_it_older() {
    let mut world = World::new();
    let tab = world.tab(world.today());
    let created = world.ws.tab(tab).unwrap().created_at;
    world.ws.touch(tab, created.plus(5)).unwrap();
    world.ws.touch(tab, created.plus(2)).unwrap();
    assert_eq!(world.ws.tab(tab).unwrap().last_active_at, created.plus(5));
}

#[test]
fn an_icon_can_change_and_disappear() {
    let mut world = World::new();
    let tab = world.tab(world.today());
    world.ws.set_favicon(tab, Some("icon".into())).unwrap();
    assert_eq!(world.ws.tab(tab).unwrap().favicon.as_deref(), Some("icon"));
    world.ws.set_favicon(tab, None).unwrap();
    assert_eq!(world.ws.tab(tab).unwrap().favicon, None);
}
