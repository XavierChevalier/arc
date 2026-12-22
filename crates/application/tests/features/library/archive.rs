//! The archive.

use super::*;

/// Opens a tab then archives it, as if it had been closed.
fn archived(browser: &mut Browser, url: &str) -> TabId {
    let tab = browser.open(url);
    let now = browser.now();
    browser.arrange(|state| {
        let reason = ArchiveReason::Closed;
        state.workspace.archive_item(tab, reason, now).unwrap();
        state.pages.remove(&tab);
    });
    tab
}

fn addresses(browser: &Browser) -> Vec<&str> {
    let archive = browser.state().workspace.archive().iter();
    archive.map(|entry| entry.tab.url.as_str()).collect()
}

#[test]
fn a_restored_tab_is_shown_in_the_space_it_came_from() {
    let mut browser = Browser::new();
    let home = browser.window().space;
    let tab = archived(&mut browser, "https://example.com/");
    new_space(&mut browser);
    browser.send(LibraryCommand::Restore(tab));
    assert_eq!(browser.window().space, home);
    assert_eq!(browser.active_tab(), Some(tab));
    assert_eq!(browser.engine().visible_pages(), [tab]);
    assert_eq!(addresses(&browser), [""; 0]);
}

#[test]
fn a_tab_whose_space_is_gone_comes_back_in_the_current_one() {
    let mut browser = Browser::new();
    let home = browser.window().space;
    let work = new_space(&mut browser);
    let tab = archived(&mut browser, "https://example.com/");
    browser.send(SpaceCommand::Delete(work));
    browser.send(LibraryCommand::Restore(tab));
    assert_eq!(browser.window().space, home);
    assert_eq!(browser.active_tab(), Some(tab));
}

#[test]
fn a_tab_is_forgotten_one_at_a_time() {
    let mut browser = Browser::new();
    let first = archived(&mut browser, "https://one.example/");
    archived(&mut browser, "https://two.example/");
    browser.send(LibraryCommand::RemoveArchived(first));
    browser.send(LibraryCommand::RemoveArchived(first));
    assert_eq!(addresses(&browser), ["https://two.example/"]);
}

#[test]
fn everything_is_forgotten_once_the_user_agrees() {
    let mut browser = Browser::new();
    archived(&mut browser, "https://example.com/");
    browser.send(LibraryCommand::ClearArchive);
    assert_eq!(addresses(&browser).len(), 1);
    browser.send(Command::Confirm(true));
    assert_eq!(addresses(&browser).len(), 0);
}

/// The disk keeps the previous copy of every document, in case the present one is damaged.
#[test]
fn the_previous_copy_is_forgotten_once_the_archive_without_it_is_saved() {
    let mut browser = Browser::new();
    let first = archived(&mut browser, "https://one.example/");
    archived(&mut browser, "https://two.example/");
    browser.take_effects();
    let forgetting = Effect::ForgetPrevious(DocumentKey::Workspace);
    let erasures = [
        LibraryCommand::RemoveArchived(first),
        LibraryCommand::ClearArchiveConfirmed,
    ];
    for erasure in erasures {
        browser.send(erasure);
        // The disk of the tests checks that the document is saved before.
        assert_eq!(browser.take_effects().last(), Some(&forgetting));
    }
}

#[test]
fn there_is_nothing_to_ask_about_an_empty_archive() {
    let mut browser = Browser::new();
    browser.send(LibraryCommand::ClearArchive);
    assert_eq!(browser.window().overlay, None);
}

#[test]
fn a_search_lasts_as_long_as_the_library_is_on_screen() {
    let mut browser = Browser::new();
    let other = browser.open("https://example.com/");
    browser.send(LibraryCommand::Open(LibrarySection::Archive));
    browser.send(LibraryCommand::SearchArchive("bread".into()));
    browser.send(LibraryCommand::Open(LibrarySection::Archive));
    assert_eq!(browser.state().library.archive_query, "bread");
    browser.activate(other);
    browser.send(LibraryCommand::Open(LibrarySection::Archive));
    assert_eq!(browser.state().library.archive_query, "");
}
