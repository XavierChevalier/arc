//! The import section of the settings, and the same pieces in the welcome page.

#![allow(clippy::unwrap_used, reason = "a helper that fails fails its test")]

use super::*;
use crate::library::section_of_card;
use solstice_application::effect::{Effect, FileRequest, SystemRequest};
use solstice_application::event::StorageEvent;
use solstice_application::features::import::{ImportCommand, ImportSource};
use solstice_application::features::settings::SettingsCommand;
use solstice_application::internal_page::SettingsSection;
use solstice_application::ports::system::FileDialogKind;
use solstice_domain::importing::ImportFormat;

pub(super) const NOT_A_FILE: &str = "%PDF-1.7";

const BOOKMARKS: &str = r#"<!DOCTYPE NETSCAPE-Bookmark-file-1>
<DL><p>
    <DT><H3>Bread</H3>
    <DL><p>
        <DT><A HREF="https://oven.example/">Oven</A>
        <DT><A HREF="https://flour.example/">Flour</A>
    </DL><p>
    <DT><A HREF="https://news.example/">News</A>
</DL><p>"#;

fn sources() -> Vec<ImportSource> {
    let source = |name: &str, format| ImportSource {
        name: name.into(),
        path: format!("/home/ada/{name}").into(),
        format,
        history: None,
    };
    vec![
        source("Chromium", ImportFormat::ChromiumBookmarks),
        source("Chromium, Work", ImportFormat::ChromiumBookmarks),
        source("Other", ImportFormat::SidebarJson),
    ]
}

pub(super) fn browsers_found(browser: &mut Browser) {
    browser.storage(StorageEvent::BrowsersFound(sources()));
}

/// The section of the settings, once the browsers of the computer are known.
pub(super) fn section() -> Browser {
    let mut browser = Browser::new();
    browser.send(SettingsCommand::Open(SettingsSection::Import));
    browsers_found(&mut browser);
    browser.take_effects();
    browser
}

/// The disk gives the file that was asked for.
fn disk_gives(browser: &mut Browser, content: &str) {
    let effects = browser.take_effects();
    let ask = effects.iter().find_map(|effect| match effect {
        Effect::File(FileRequest::Read { ask, .. }) => Some(*ask),
        _ => None,
    });
    let bytes = content.as_bytes().to_vec();
    browser.storage(StorageEvent::FileRead {
        ask: ask.unwrap(),
        bytes,
    });
}

pub(super) fn refused(content: &str) -> Browser {
    let mut browser = section();
    browser.send(ImportCommand::From("/home/ada/Chromium".into()));
    disk_gives(&mut browser, content);
    browser
}

pub(super) fn read() -> Browser {
    refused(BOOKMARKS)
}

#[test]
fn the_browsers_of_the_computer_are_offered() {
    let mut screen = screen(section());
    assert!(screen.exists(label("Spaces, pinned tabs and favourites")));
    screen.click(button("Import from Chromium, Work"));
    let from: Command = ImportCommand::From("/home/ada/Chromium, Work".into()).into();
    assert_eq!(screen.messages(), [from]);
    assert!(screen.exists(role(Role::ProgressIndicator).named("Reading the file…")));
    assert!(screen.find(button("Import from Chromium")).disabled);
}

#[test]
fn each_browser_tells_what_it_can_give() {
    let offered = |format, history: Option<&str>| {
        let mut browser = section();
        browser.storage(StorageEvent::BrowsersFound(vec![ImportSource {
            name: "Chromium".into(),
            path: "/home/ada/file".into(),
            format,
            history: history.map(Into::into),
        }]));
        screen(browser)
    };
    let database = Some("/home/ada/History");
    for (format, history, words) in [
        (ImportFormat::ChromiumBookmarks, None, "Bookmarks"),
        (
            ImportFormat::ChromiumBookmarks,
            database,
            "Bookmarks and history",
        ),
        (ImportFormat::ChromiumHistory, None, "History"),
        (ImportFormat::FirefoxPlaces, None, "Bookmarks and history"),
        (
            ImportFormat::SidebarJson,
            database,
            "Spaces, pinned tabs, favourites and history",
        ),
    ] {
        assert!(
            offered(format, history).exists(label(words)),
            "{format:?}: {words}"
        );
    }
}

#[test]
fn a_computer_without_another_browser_can_be_searched_again() {
    let mut browser = section();
    browser.storage(StorageEvent::BrowsersFound(Vec::new()));
    let mut screen = screen(browser);
    assert!(screen.exists(label("No other browser was found on this computer.")));
    screen.click(button("Look again"));
    assert_eq!(screen.messages(), [ImportCommand::LookForBrowsers.into()]);
}

#[test]
fn a_file_is_chosen_with_a_dialog() {
    let mut screen = screen(section());
    screen.click(button("Choose a file…"));
    screen.set(|browser| {
        let requests = browser.take_system_requests();
        let opens = |request: &SystemRequest| matches!(request, SystemRequest::ShowDialog { dialog, .. } if dialog.kind == FileDialogKind::OpenFile);
        assert!(requests.iter().any(opens), "{requests:?}");
    });
}

#[test]
fn what_was_read_is_told_before_it_is_added() {
    let mut screen = screen(read());
    let before = state(&screen).workspace.tab_count();
    assert!(screen.exists(label("3 links")), "{}", screen.dump());
    screen.click(button("Add to Solstice"));
    screen.settle();
    assert_eq!(state(&screen).workspace.tab_count(), before + 3);
    assert!(!screen.exists(label("3 links")));
}

#[test]
fn what_was_read_can_be_given_up() {
    let mut screen = screen(read());
    let before = state(&screen).workspace.tab_count();
    screen.click(button("Cancel"));
    screen.settle();
    assert!(!screen.exists(button("Add to Solstice")));
    assert_eq!(state(&screen).workspace.tab_count(), before);
}

#[test]
fn a_file_of_another_kind_is_explained_until_it_is_closed() {
    let mut screen = screen(refused(NOT_A_FILE));
    let why = label(
        "Solstice does not recognise this file. In the other browser, export the bookmarks as HTML, then choose that file.",
    );
    assert!(screen.exists(why.clone()));
    let close = button("Close").within(solstice_ui::testing::key("problem"));
    screen.click(close);
    screen.settle();
    assert!(!screen.exists(why));
}

#[test]
fn a_file_without_a_link_has_nothing_to_add() {
    let empty = "<!DOCTYPE NETSCAPE-Bookmark-file-1>\n<DL><p>\n</DL><p>";
    let screen = screen(refused(empty));
    assert!(screen.exists(label("There is nothing to bring from this file.")));
    assert!(!screen.exists(button("Add to Solstice")));
}

#[test]
fn everything_can_leave_in_a_file() {
    let mut screen = screen(section());
    screen.click(button("Export…"));
    assert_eq!(screen.messages(), [ImportCommand::Export.into()]);
}

#[test]
fn the_welcome_page_offers_the_same_browsers() {
    let mut browser = step(2);
    browsers_found(&mut browser);
    let screen = screen(browser);
    assert!(screen.exists(button("Import from Chromium")));
}

#[test]
fn the_section_looks_like_its_reference() {
    assert_golden("screens/import-ready", &section_of_card(read()));
}

#[test]
fn a_refused_file_looks_like_its_reference() {
    let mut browser = refused(NOT_A_FILE);
    in_french(&mut browser);
    at_night(&mut browser);
    assert_golden("screens/import-refused", &section_of_card(browser));
}
