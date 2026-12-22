//! The rows of the sidebar.

use super::*;

#[test]
fn closing_takes_what_is_in_front() {
    let mut browser = Browser::new();
    let below = browser.open("https://below.example/");
    let tab = browser.open("https://example.com/");
    let close = |browser: &Browser| command(browser, ids::CLOSE_TAB);
    assert_eq!(close(&browser), Some(TabCommand::Close(tab.into()).into()));

    browser.send(SidebarCommand::ToggleSelected(below.into()));
    assert_eq!(close(&browser), Some(TabCommand::CloseSelection.into()));

    preview(&mut browser, "https://preview.example/");
    assert_eq!(close(&browser), Some(PreviewCommand::Close.into()));

    mini(&mut browser, "https://mini.example/");
    assert_eq!(close(&browser), Some(WindowCommand::Close.into()));
}

#[test]
fn a_split_is_handled_as_one_row_and_its_panes_as_pages() {
    let mut browser = Browser::new();
    let right = browser.open("https://right.example/");
    let left = browser.open("https://left.example/");
    let row = ItemId::from(split(&mut browser, left, right));
    for (id, expected) in [
        (ids::CLOSE_TAB, TabCommand::Close(row)),
        (ids::TOGGLE_PIN, TabCommand::TogglePin(row)),
        (ids::DUPLICATE_TAB, TabCommand::Duplicate(row)),
        (ids::TOGGLE_FAVORITE, TabCommand::ToggleFavorite(left)),
        (ids::COPY_ADDRESS, TabCommand::CopyAddress(left)),
    ] {
        assert_eq!(command(&browser, id), Some(expected.into()), "{id}");
    }
    let renaming = SidebarCommand::StartRenaming(Renaming::Item(row));
    assert_eq!(command(&browser, ids::RENAME_TAB), Some(renaming.into()));
}

#[test]
fn a_favourite_is_renamed_like_any_tab() {
    let mut browser = Browser::new();
    let tab = browser.open("https://example.com/");
    let space = browser.window().space;
    browser.arrange(|state| state.workspace.toggle_favorite(tab, space).unwrap());
    let renaming = SidebarCommand::StartRenaming(Renaming::Item(tab.into()));
    assert_eq!(command(&browser, ids::RENAME_TAB), Some(renaming.into()));
}

#[test]
fn a_kept_tab_returns_home_only_when_it_is_away() {
    let mut browser = Browser::new();
    let tab = browser.open("https://example.com/");
    let space = browser.window().space;
    assert_eq!(command(&browser, ids::RETURN_HOME), None);
    browser.arrange(|state| state.workspace.toggle_pin(tab, space).unwrap());
    assert_eq!(command(&browser, ids::RETURN_HOME), None);
    with_page(&mut browser, |page| {
        page.url = "https://example.com/2".into();
    });
    let expected = TabCommand::ReturnHome(tab).into();
    assert_eq!(command(&browser, ids::RETURN_HOME), Some(expected));
}

#[test]
fn a_clean_address_has_lost_its_trackers() {
    let mut browser = Browser::new();
    browser.open("https://example.com/?id=7&utm_source=letter");
    browser.take_effects();
    browser.send(Command::Action(ids::COPY_CLEAN_ADDRESS));
    let address = ClipboardContent::Text("https://example.com/?id=7".into());
    let copy = SystemRequest::Copy(address);
    assert_eq!(browser.take_system_requests(), [copy]);
    let said: Vec<_> = browser
        .window()
        .toasts
        .iter()
        .map(|it| &it.message)
        .collect();
    assert_eq!(said, [&Message::AddressCopied]);
}

#[test]
fn a_row_moves_one_place_at_a_time_and_stops_at_the_ends() {
    let mut browser = Browser::new();
    let bottom = browser.open("https://one.example/");
    let middle = browser.open("https://two.example/");
    let top = browser.open("https://three.example/");
    browser.activate(middle);
    let space = browser.window().space;
    let today = |browser: &Browser| {
        let space = browser.state().workspace.space(space).unwrap();
        space.today.clone()
    };
    // Applies the command as the tabs feature is expected to.
    let shift = |browser: &mut Browser, id: &str| match command(browser, id) {
        Some(Command::Tab(TabCommand::Move { items, to })) => {
            browser.arrange(|state| state.workspace.move_item(items[0], to).unwrap());
            true
        }
        other => {
            assert_eq!(other, None);
            false
        }
    };
    assert!(shift(&mut browser, ids::MOVE_TAB_DOWN));
    let expected: [ItemId; 3] = [top.into(), bottom.into(), middle.into()];
    assert_eq!(today(&browser), expected);
    assert!(!shift(&mut browser, ids::MOVE_TAB_DOWN));
    assert!(shift(&mut browser, ids::MOVE_TAB_UP));
    assert!(shift(&mut browser, ids::MOVE_TAB_UP));
    let expected: [ItemId; 3] = [middle.into(), top.into(), bottom.into()];
    assert_eq!(today(&browser), expected);
    assert!(!shift(&mut browser, ids::MOVE_TAB_UP));
}

#[test]
fn the_only_tab_has_no_neighbour() {
    let mut browser = Browser::new();
    browser.open("https://example.com/");
    for id in [
        ids::NEXT_TAB,
        ids::PREVIOUS_TAB,
        ids::SWITCH_TAB,
        ids::SWITCH_TAB_BACK,
        ids::MOVE_TAB_UP,
        ids::MOVE_TAB_DOWN,
        ids::CLEAR_TODAY,
        ids::GO_TO_TAB[0],
        ids::GO_TO_TAB[1],
    ] {
        assert_eq!(command(&browser, id), None, "{id}");
    }
}

#[test]
fn the_tabs_of_other_spaces_are_not_recent_here() {
    let mut browser = Browser::new();
    browser.open("https://one.example/");
    browser.open("https://two.example/");
    assert!(command(&browser, ids::SWITCH_TAB).is_some());
    add_space(&mut browser);
    browser.open("https://three.example/");
    assert_eq!(command(&browser, ids::SWITCH_TAB), None);
}

#[test]
fn numbers_and_neighbours_follow_the_sidebar() {
    let mut browser = Browser::new();
    let bottom = browser.open("https://one.example/");
    let middle = browser.open("https://two.example/");
    let top = browser.open("https://three.example/");
    browser.activate(middle);
    for (id, tab) in [
        (ids::GO_TO_TAB[0], top),
        (ids::GO_TO_TAB[2], bottom),
        (ids::NEXT_TAB, bottom),
        (ids::PREVIOUS_TAB, top),
    ] {
        let expected = TabCommand::Activate(tab.into()).into();
        assert_eq!(command(&browser, id), Some(expected), "{id}");
    }
}

#[test]
fn a_tab_that_expired_is_not_one_the_user_closed() {
    let mut browser = Browser::new();
    let tab = browser.open("https://example.com/");
    let now = browser.now();
    browser.arrange(|state| {
        let reason = ArchiveReason::Expired;
        state.workspace.archive_item(tab, reason, now).unwrap();
    });
    assert_eq!(command(&browser, ids::REOPEN_TAB), None);
}

#[test]
fn titles_are_tidied_when_they_are_not_already() {
    let mut browser = Browser::new();
    assert_eq!(command(&browser, ids::TIDY_TITLES), None);
    browser.arrange(|state| state.settings.tidy_tab_titles = false);
    let Some(Command::Settings(SettingsCommand::Replace(settings))) =
        command(&browser, ids::TIDY_TITLES)
    else {
        panic!("titles can be tidied");
    };
    assert!(settings.tidy_tab_titles);
}
