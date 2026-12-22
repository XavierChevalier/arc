//! The library: the list of its sections, and three of its pages.

mod archive;
mod downloads;
mod history;

use crate::support::{crop, picture, screen};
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
use solstice_ui::Role;
use solstice_ui::testing::{label, role};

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
    let dump = screen.dump();
    let chosen: Vec<_> = dump
        .lines()
        .filter(|line| line.contains("selected"))
        .collect();
    assert_eq!(chosen.len(), 1, "{dump}");
    assert!(chosen[0].contains("History"), "{dump}");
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
    let count = running.count().to_string();
    let screen = screen(browser);
    assert!(screen.exists(label(count).within(role(Role::Tab).named("Downloads"))));
}

#[test]
fn shots() {
    let folder = std::path::PathBuf::from(std::env::var("SHOTS").unwrap_or_default());
    if folder.as_os_str().is_empty() {
        return;
    }
    for (name, french, dark, scale) in [
        ("en", false, false, 1.0),
        ("fr2", true, false, 2.0),
        ("dark", false, true, 1.0),
        ("frdark2", true, true, 2.0),
    ] {
        for section in ["archive", "history", "downloads"] {
            for full in [true, false] {
                let mut browser = Browser::new();
                if french {
                    in_french(&mut browser);
                }
                if dark {
                    at_night(&mut browser);
                }
                if full {
                    archive::fill(&mut browser);
                    history::fill(&mut browser);
                    downloads::fill(&mut browser);
                }
                visit(&mut browser, &format!("solstice://library/{section}"));
                let image = card(browser, scale);
                let kind = if full { "full" } else { "empty" };
                image
                    .save(folder.join(format!("{section}-{kind}-{name}.png")))
                    .unwrap();
            }
        }
    }
    let _ = Rect::default();
}
