//! The library: the list of its sections, and three of its pages.

mod archive;
mod downloads;
mod history;
pub(crate) mod shots;

use crate::support::{Screen, crop, picture, screen};
use image::RgbaImage;
use solstice_application::Command;
use solstice_application::features::library::LibraryCommand;
use solstice_application::features::tabs::TabCommand;
use solstice_application::internal_page::LibrarySection;
use solstice_domain::geometry::Rect;
use solstice_domain::library::DownloadStatus;
use solstice_domain::page::Disposition;
use solstice_domain::settings::LanguagePreference;
use solstice_domain::time::{HOUR, MINUTE, Timestamp};
use solstice_testkit::browser::{Browser, START};
use solstice_testkit::golden::assert_golden;
use solstice_ui::Role;
use solstice_ui::testing::{Query, button, key, label, role};

/// Opens a page of the browser in a new tab.
pub(crate) fn visit(browser: &mut Browser, address: &str) {
    browser.send(TabCommand::Open {
        url: address.into(),
        disposition: Disposition::NewTab,
    });
}

pub(crate) fn in_french(browser: &mut Browser) {
    browser.arrange(|state| state.settings.language = LanguagePreference::French);
}

pub(crate) fn at_night(browser: &mut Browser) {
    browser.arrange(|state| state.system.dark = true);
}

/// The part of the window where the page is.
pub(crate) fn card(browser: Browser, scale: f32) -> RgbaImage {
    let card = browser.state().layout(browser.window()).card;
    crop(&picture(browser, scale), card, scale)
}

/// The same without the list of sections, which other tests look at.
pub(crate) fn section_of_card(browser: Browser) -> RgbaImage {
    const SECTIONS: f32 = 216.0;
    let card = card(browser, 1.0);
    let place = Rect {
        x: SECTIONS,
        y: 0.0,
        width: card.width() as f32 - SECTIONS,
        height: card.height() as f32,
    };
    crop(&card, place, 1.0)
}

fn heading(words: &str) -> Query {
    role(Role::Heading).named(words).within(key("list"))
}

fn ago(hours: i64, minutes: i64) -> Timestamp {
    START.plus(-hours * HOUR - minutes * MINUTE)
}

#[test]
fn every_section_of_the_library_can_be_reached() {
    let mut browser = Browser::new();
    visit(&mut browser, "solstice://library/archive");
    let mut screen = screen(browser);
    let sections = [
        ("Archive", LibrarySection::Archive),
        ("History", LibrarySection::History),
        ("Downloads", LibrarySection::Downloads),
        ("Boards", LibrarySection::Boards),
        ("Notes", LibrarySection::Notes),
        ("Tweaks", LibrarySection::Tweaks),
    ];
    for (name, section) in sections {
        screen.take_messages();
        screen.click(role(Role::Tab).named(name));
        let expected: Command = LibraryCommand::Open(section).into();
        assert_eq!(screen.messages(), [expected]);
    }
}

#[test]
fn the_section_on_screen_is_the_chosen_one() {
    let mut browser = Browser::new();
    visit(&mut browser, "solstice://library/history");
    let screen = screen(browser);
    let sections = role(Role::TabList).named("Sections of the library");
    let sections = screen.find_all(role(Role::Tab).within(sections));
    let chosen = sections.iter().filter(|section| section.selected);
    let names: Vec<_> = chosen.map(|section| section.name.as_str()).collect();
    assert_eq!(names, ["History"]);
}

#[test]
fn a_narrow_pane_keeps_the_icons_of_the_sections() {
    let mut browser = Browser::new();
    visit(&mut browser, "solstice://library/archive");
    let page = browser.active_tab().unwrap();
    browser.arrange(|state| {
        let (_, window) = state.windows.iter_mut().next().unwrap();
        window.size = solstice_domain::geometry::Size::new(720.0, 600.0);
    });
    assert_eq!(browser.active_tab(), Some(page));
    let screen = screen(browser).size(720.0, 600.0);
    assert!(!screen.exists(label("History")), "{}", screen.dump());
    assert!(screen.exists(role(Role::Tab).named("History")));
}

#[test]
fn the_files_on_their_way_are_counted_beside_the_name_of_their_section() {
    let mut browser = Browser::new();
    downloads::fill(&mut browser);
    visit(&mut browser, "solstice://library/archive");
    let running = browser.state().downloads.iter();
    let running = running.filter(|file| file.status == DownloadStatus::InProgress);
    let count = running.count();
    let screen = screen(browser);
    let section = screen.find(role(Role::Tab).named("Downloads"));
    let told = format!("{count} in progress");
    assert_eq!(section.description, Some(told));
}

#[test]
fn the_archive_looks_like_its_reference() {
    let mut browser = Browser::new();
    archive::fill(&mut browser);
    visit(&mut browser, "solstice://library/archive");
    assert_golden("screens/library-archive", &card(browser, 1.0));
}

#[test]
fn the_history_at_night_looks_like_its_reference() {
    let mut browser = Browser::new();
    in_french(&mut browser);
    at_night(&mut browser);
    history::open(&mut browser, 12, false);
    assert_golden("screens/library-history", &card(browser, 1.0));
}

#[test]
fn the_downloads_look_like_their_reference() {
    let mut browser = Browser::new();
    downloads::fill(&mut browser);
    visit(&mut browser, "solstice://library/downloads");
    assert_golden("screens/library-downloads", &card(browser, 1.0));
}

#[test]
fn a_page_with_nothing_looks_like_its_reference() {
    let mut browser = Browser::new();
    at_night(&mut browser);
    visit(&mut browser, "solstice://library/downloads");
    assert_golden("screens/library-empty", &card(browser, 1.0));
}
