//! Windows, the library and the application.

use super::*;

#[test]
fn a_mini_window_only_offers_what_concerns_its_page() {
    let mut browser = busy();
    let before = browser.window().space;
    let page = mini(&mut browser, "https://example.com/");
    let expected = BTreeSet::from([
        ids::CLOSE_TAB,
        ids::COPY_ADDRESS,
        ids::COPY_CLEAN_ADDRESS,
        ids::COPY_ADDRESS_AS_MARKDOWN,
        ids::RELOAD,
        ids::HARD_RELOAD,
        ids::FIND,
        ids::ZOOM_IN,
        ids::ZOOM_OUT,
        ids::PRINT,
        ids::SAVE_PDF,
        ids::CAPTURE,
        ids::CAPTURE_FULL_PAGE,
        ids::VIEW_SOURCE,
        ids::DEVELOPER_TOOLS,
        ids::TOGGLE_MUTE,
        ids::EDIT_ADDRESS,
        ids::SHOW_ACTIONS,
        ids::FULL_SCREEN,
        ids::NEW_WINDOW,
        ids::NEW_PRIVATE_WINDOW,
        ids::NEW_MINI_WINDOW,
        ids::MOVE_TO_SPACE,
        ids::MINIMIZE_WINDOW,
        ids::CLOSE_WINDOW,
        ids::SET_DEFAULT_BROWSER,
        ids::QUIT,
    ]);
    assert_eq!(available(&browser), expected);
    let send = PreviewCommand::SendToSpace(before);
    assert_eq!(command(&browser, ids::MOVE_TO_SPACE), Some(send.into()));
    let copy = TabCommand::CopyAddress(page);
    assert_eq!(command(&browser, ids::COPY_ADDRESS), Some(copy.into()));
}

#[test]
fn an_address_is_edited_where_there_is_one_and_typed_where_there_is_none() {
    let mut browser = Browser::new();
    let open = |mode| Some(CommandBarCommand::Open(mode).into());
    let new_tab = open(CommandBarMode::NewTab);
    assert_eq!(command(&browser, ids::EDIT_ADDRESS), new_tab);
    browser.open("https://example.com/");
    let edit = open(CommandBarMode::EditAddress);
    assert_eq!(command(&browser, ids::EDIT_ADDRESS), edit);
    assert_eq!(command(&browser, ids::NEW_TAB), new_tab);
}

#[test]
fn each_place_of_the_browser_opens_on_the_right_section() {
    let browser = Browser::with_documents(Documents::default());
    for (id, section) in [
        (ids::LIBRARY, LibrarySection::Archive),
        (ids::ARCHIVE, LibrarySection::Archive),
        (ids::HISTORY, LibrarySection::History),
        (ids::DOWNLOADS, LibrarySection::Downloads),
    ] {
        let expected = LibraryCommand::Open(section).into();
        assert_eq!(command(&browser, id), Some(expected), "{id}");
    }
    for (id, section) in [
        (ids::SETTINGS, SettingsSection::General),
        (ids::CLEAR_BROWSING_DATA, SettingsSection::Privacy),
        (ids::IMPORT_DATA, SettingsSection::Import),
    ] {
        let expected = SettingsCommand::Open(section).into();
        assert_eq!(command(&browser, id), Some(expected), "{id}");
    }
}

#[test]
fn history_opens_on_the_history() {
    let mut browser = Browser::new();
    browser.send(Command::Action(ids::HISTORY));
    let tab = browser.active_tab().unwrap();
    assert_eq!(
        browser.state().internal_page(tab),
        Some(InternalPage::Library(LibrarySection::History))
    );
}

#[test]
fn nothing_is_asked_to_the_default_browser() {
    let mut browser = Browser::new();
    assert!(command(&browser, ids::SET_DEFAULT_BROWSER).is_some());
    browser.arrange(|state| state.default_browser = DefaultBrowser::Yes);
    assert_eq!(command(&browser, ids::SET_DEFAULT_BROWSER), None);
}

/// On macOS, where the menu bar is there without any window.
fn without_window() -> Browser {
    let mut boot = boot_with(Documents::default());
    boot.environment.platform = Platform::MacOs;
    let mut browser = Browser::boot(boot, START);
    browser.send(WindowCommand::Close);
    assert!(browser.state().windows.is_empty());
    browser.take_effects();
    browser
}

#[test]
fn without_a_window_one_opens_for_what_needs_it() {
    let choose = |id: &str| {
        let mut browser = without_window();
        browser.system(SystemEvent::MenuChosen(id.into()));
        browser
    };
    assert_eq!(choose(ids::NEW_WINDOW).window().kind, WindowKind::Main);
    let private = choose(ids::NEW_PRIVATE_WINDOW);
    assert_eq!(private.window().kind, WindowKind::Private);
    assert_eq!(private.state().windows.len(), 1);
    assert_eq!(choose(ids::NEW_MINI_WINDOW).window().kind, WindowKind::Mini);
    assert!(choose(ids::NEW_TAB).window().command_bar().is_some());
    assert!(choose(ids::SETTINGS).active_tab().is_some());
}

#[test]
fn without_a_window_the_browser_can_be_left() {
    let mut browser = without_window();
    browser.system(SystemEvent::MenuChosen(ids::QUIT.into()));
    assert_eq!(browser.take_effects(), [Effect::Quit]);
    assert!(browser.state().windows.is_empty());
}

#[test]
fn without_a_window_nothing_opens_for_what_is_about_one() {
    for id in [ids::CLOSE_TAB, ids::RELOAD, ids::CLOSE_WINDOW, ids::FIND] {
        let mut browser = without_window();
        browser.system(SystemEvent::MenuChosen(id.into()));
        assert!(browser.state().windows.is_empty(), "{id}");
    }
}
