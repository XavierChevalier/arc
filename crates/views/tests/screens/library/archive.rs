//! The tabs that were closed.

#![allow(clippy::unwrap_used, reason = "a helper that fails fails its test")]

use super::*;
use solstice_application::state::{Overlay, Question};
use solstice_domain::ids::TabId;
use solstice_domain::workspace::{ArchiveReason, Destination, Tab};

const TABS: [(&str, &str, i64, i64, ArchiveReason); 9] = [
    (
        "Night trains of Europe, timetable for the winter",
        "https://trains.example/night/winter",
        0,
        12,
        ArchiveReason::Closed,
    ),
    (
        "How lighthouses found their rhythm",
        "https://www.harbour.example/lighthouses",
        2,
        5,
        ArchiveReason::Closed,
    ),
    (
        "Weather in Brest",
        "https://weather.example/brest",
        7,
        40,
        ArchiveReason::Expired,
    ),
    (
        "A very long title about the repair of wooden boats, their hulls, their masts, their sails and the people who still know how to do it",
        "https://boats.example/repair",
        14,
        0,
        ArchiveReason::Closed,
    ),
    (
        "Rye bread, two days, no knead",
        "https://kitchen.example/bread",
        20,
        10,
        ArchiveReason::Expired,
    ),
    (
        "Orion rising over the Alps",
        "https://sky.example/orion",
        27,
        31,
        ArchiveReason::Closed,
    ),
    (
        "Invoice 2025-117",
        "https://accounts.example/invoices/117",
        51,
        2,
        ArchiveReason::Cleared,
    ),
    (
        "",
        "https://notes.example/untitled",
        53,
        0,
        ArchiveReason::Expired,
    ),
    (
        "Solstices et équinoxes : pourquoi les jours raccourcissent",
        "https://astronomie.example/solstices",
        75,
        20,
        ArchiveReason::Closed,
    ),
];

pub(super) fn fill(browser: &mut Browser) {
    let space = browser.window().space;
    browser.arrange(|state| {
        for (rank, (title, url, hours, minutes, reason)) in TABS.iter().enumerate().rev() {
            let id = TabId(5_000 + rank as u64);
            let at = ago(*hours, *minutes);
            let mut tab = Tab::new(id, *url, at);
            tab.title = (*title).into();
            let today = Destination::Today { space, index: 0 };
            state.workspace.insert_tab(tab, today).unwrap();
            state.workspace.archive_item(id, *reason, at).unwrap();
        }
    });
}

fn archive() -> Screen {
    let mut browser = Browser::new();
    fill(&mut browser);
    visit(&mut browser, "solstice://library/archive");
    screen(browser)
}

fn closed(title: &str) -> Query {
    role(Role::Link).named(title)
}

fn row(title: &str) -> Query {
    role(Role::ListItem).containing(title)
}

fn is_archived(screen: &Screen, tab: TabId) -> bool {
    let workspace = &screen.state().state().workspace;
    workspace.archive().iter().any(|entry| entry.tab.id == tab)
}

#[test]
fn closed_tabs_are_listed_by_day() {
    let screen = archive();
    let today = screen.bounds(heading("Today")).y;
    let yesterday = screen.bounds(heading("Yesterday")).y;
    let lighthouses = screen
        .bounds(closed("How lighthouses found their rhythm"))
        .y;
    let orion = screen.bounds(closed("Orion rising over the Alps")).y;
    assert!(today < lighthouses && lighthouses < yesterday && yesterday < orion);
}

#[test]
fn a_tab_put_away_by_itself_says_so() {
    let screen = archive();
    let told = screen.find_all(role(Role::Image).named("Put away after a while without use"));
    let expired = TABS
        .iter()
        .filter(|(.., reason)| *reason == ArchiveReason::Expired);
    assert_eq!(told.len(), expired.count());
}

#[test]
fn a_closed_board_is_not_taken_for_a_site() {
    let mut browser = Browser::new();
    let board = browser.open("solstice://board/7");
    browser.arrange(|state| {
        state.workspace.set_title(board, "Garden").unwrap();
        let closed = ArchiveReason::Closed;
        state.workspace.archive_item(board, closed, START).unwrap();
    });
    visit(&mut browser, "solstice://library/archive");
    let screen = screen(browser);
    let place = screen.find(closed("Garden")).description.unwrap();
    assert!(place.starts_with("Boards, "), "{place}");
}

#[test]
fn a_closed_tab_comes_back_with_a_click() {
    let mut screen = archive();
    screen.click(closed("How lighthouses found their rhythm"));
    let tab = TabId(5_001);
    assert_eq!(screen.messages(), [LibraryCommand::Restore(tab).into()]);
    assert_eq!(screen.state().active_tab(), Some(tab));
}

#[test]
fn a_closed_tab_can_be_forgotten() {
    let mut screen = archive();
    screen.hover(closed("Weather in Brest"));
    screen.click(button("Remove from the archive").within(row("Weather in Brest")));
    screen.settle();
    assert!(!screen.exists(closed("Weather in Brest")));
    assert!(!is_archived(&screen, TabId(5_002)));
    assert!(is_archived(&screen, TabId(5_001)));
}

#[test]
fn searching_the_archive_keeps_what_matches() {
    let mut screen = archive();
    screen.click(role(Role::SearchInput).named("Search the archive"));
    screen.type_text("rhythm");
    assert!(screen.exists(closed("How lighthouses found their rhythm")));
    assert!(!screen.exists(closed("Weather in Brest")));
    screen.type_text(" zebra");
    assert!(screen.exists(label("Nothing found")));
    screen.click(button("Clear the search"));
    screen.settle();
    assert!(screen.exists(closed("Weather in Brest")));
}

#[test]
fn emptying_the_archive_waits_for_an_answer() {
    let mut screen = archive();
    screen.click(button("Empty the archive…"));
    let Some(Overlay::Confirm(confirmation)) = &screen.state().window().overlay else {
        panic!("a question");
    };
    assert_eq!(confirmation.question, Question::ClearArchive);
    assert!(is_archived(&screen, TabId(5_001)));
    screen.set(|browser| browser.send(Command::Confirm(true)));
    screen.settle();
    assert!(screen.exists(label("Nothing in the archive yet")));
}
