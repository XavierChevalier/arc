//! The pages that were visited.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "a helper that fails fails its test"
)]

use super::*;
use crate::support::screen_at;
use solstice_application::effect::{Effect, HistoryRequest};
use solstice_application::event::StorageEvent;
use solstice_application::features::library::{Clearing, HistoryCommand};
use solstice_application::ports::storage::{HistoryCursor, HistoryPage, HistoryQuery};
use solstice_application::ports::system::AskId;
use solstice_domain::ids::ProfileId;
use solstice_domain::library::{HistoryEntry, TimeRange};
use solstice_ui::Fonts;

/// The latest visit has the highest number.
const FIRST: i64 = 1_000;

const VISITS: [(&str, &str, i64, i64); 12] = [
    (
        "Night trains of Europe, timetable for the winter",
        "https://trains.example/night/winter",
        0,
        2,
    ),
    (
        "Search: night train brest vienna",
        "https://search.example/?q=night+train",
        0,
        4,
    ),
    (
        "How lighthouses found their rhythm",
        "https://www.harbour.example/lighthouses",
        1,
        5,
    ),
    (
        "A very long title about the repair of wooden boats, their hulls, their masts, their sails and the people who still know how to do it",
        "https://boats.example/repair",
        3,
        0,
    ),
    ("Weather in Brest", "https://weather.example/brest", 7, 40),
    (
        "Rye bread, two days, no knead",
        "https://kitchen.example/bread",
        14,
        10,
    ),
    (
        "Orion rising over the Alps",
        "https://sky.example/orion",
        15,
        31,
    ),
    ("", "https://notes.example/untitled/page", 16, 0),
    (
        "Solstices et équinoxes : pourquoi les jours raccourcissent",
        "https://astronomie.example/solstices",
        20,
        20,
    ),
    ("Tide tables", "https://harbour.example/tides", 42, 20),
    (
        "Maps of the coast, 1693",
        "https://archive.example/maps/1693",
        43,
        20,
    ),
    ("Rust, the book", "https://doc.example/book", 44, 20),
];

/// The first visits, and more when there are more than the usual ones.
fn visits(profile: ProfileId, count: usize) -> Vec<HistoryEntry> {
    let older = (VISITS.len()..count).map(|rank| {
        let hours = 72 + i64::try_from(rank).unwrap();
        let title = format!("Page {rank}");
        (title, format!("https://pages.example/{rank}"), hours, 0)
    });
    let known = VISITS.iter();
    known
        .map(|(title, url, hours, minutes)| ((*title).into(), (*url).into(), *hours, *minutes))
        .chain(older)
        .take(count)
        .enumerate()
        .map(|(rank, (title, url, hours, minutes))| HistoryEntry {
            id: FIRST - i64::try_from(rank).unwrap(),
            url,
            title,
            favicon: None,
            profile,
            visited_at: ago(hours, minutes),
            visit_count: 1,
        })
        .collect()
}

/// The storage answers the last search.
fn find(browser: &mut Browser, entries: Vec<HistoryEntry>, next: Option<HistoryCursor>) {
    let searches = searches(browser);
    let ask = searches.last().expect("a search").0;
    let page = HistoryPage { entries, next };
    browser.storage(StorageEvent::HistoryFound { ask, page });
}

fn searches(browser: &mut Browser) -> Vec<(AskId, HistoryQuery)> {
    let effects = browser.take_effects().into_iter();
    effects
        .filter_map(|effect| match effect {
            Effect::History(HistoryRequest::Search { ask, query }) => Some((ask, query)),
            _ => None,
        })
        .collect()
}

/// Opens the history, which holds so many visits. The rest comes later when `has_more`.
pub(super) fn open(browser: &mut Browser, count: usize, has_more: bool) {
    visit(browser, "solstice://library/history");
    let profile = browser.state().workspace.profiles()[0].id;
    let next = HistoryCursor {
        visited_at: ago(900, 0),
        id: 1,
    };
    find(browser, visits(profile, count), has_more.then_some(next));
}

fn history(count: usize, has_more: bool) -> Screen {
    let mut browser = Browser::new();
    open(&mut browser, count, has_more);
    screen(browser)
}

fn page(title: &str) -> Query {
    role(Role::Link).named(title)
}

const WEATHER: &str = "Weather in Brest";
const WEATHER_ID: i64 = FIRST - 4;

#[test]
fn visits_are_listed_by_day() {
    let screen = history(VISITS.len(), false);
    let yesterday = screen.bounds(heading("Yesterday")).y;
    assert!(screen.bounds(page(WEATHER)).y < yesterday);
    assert!(screen.bounds(page("Tide tables")).y > yesterday);
}

/// Rye bread was read at 18:43, universal time: the next morning on the other side of the world.
#[test]
fn days_and_hours_are_those_of_the_user() {
    let mut browser = Browser::new();
    open(&mut browser, VISITS.len(), false);
    let screen = screen_at(10 * 60, Fonts::embedded(), browser);
    let rye = page("Rye bread, two days, no knead");
    let told = screen.find(rye.clone()).description;
    assert_eq!(told.as_deref(), Some("kitchen.example, 4:43"));
    assert!(screen.bounds(rye).y < screen.bounds(heading("Yesterday")).y);
}

#[test]
fn a_visit_opens_in_a_tab_or_behind_with_a_key() {
    let mut screen = history(VISITS.len(), false);
    let url = "https://weather.example/brest";
    let open = |disposition| {
        let url = url.into();
        Command::from(TabCommand::Open { url, disposition })
    };
    screen.click(page(WEATHER));
    assert_eq!(screen.take_messages(), [open(Disposition::NewTab)]);
    let mut screen = history(VISITS.len(), false);
    screen.click(button(format!("More about {WEATHER}")));
    screen.click(role(Role::MenuItem).named("Open in the background"));
    let messages = screen.take_messages();
    assert_eq!(messages, [open(Disposition::BackgroundTab)]);
}

#[test]
fn searching_asks_the_storage() {
    let mut screen = history(VISITS.len(), false);
    screen.click(role(Role::SearchInput).named("Search the history"));
    screen.type_text("tide");
    screen.set(|browser| {
        browser.advance(1_000);
        let searches = searches(browser);
        assert_eq!(searches.last().unwrap().1.text, "tide");
    });
}

#[test]
fn a_search_without_a_result_says_so() {
    let mut screen = history(VISITS.len(), false);
    screen.set(|browser| {
        browser.send(HistoryCommand::Search("zebra".into()));
        browser.advance(1_000);
        find(browser, Vec::new(), None);
    });
    screen.settle();
    assert!(screen.exists(label("Nothing found")));
}

#[test]
fn a_visit_can_be_forgotten() {
    let mut screen = history(VISITS.len(), false);
    let row = role(Role::ListItem).containing(WEATHER);
    screen.click(button("Remove from the history").within(row));
    let delete: Command = HistoryCommand::Delete(WEATHER_ID).into();
    assert_eq!(screen.messages(), [delete]);
    screen.settle();
    assert!(!screen.exists(page(WEATHER)));
}

#[test]
fn a_whole_site_can_be_forgotten() {
    let mut screen = history(VISITS.len(), false);
    screen.click(button(format!("More about {WEATHER}")));
    screen.click(role(Role::MenuItem).named("Forget weather.example"));
    let host = "weather.example".to_owned();
    let forget: Command = HistoryCommand::DeleteHost(host).into();
    assert_eq!(screen.messages(), [forget]);
}

#[test]
fn clearing_a_period_waits_for_an_answer() {
    let mut screen = history(VISITS.len(), false);
    // The sidebar has a button of the same name.
    screen.click(key("clear-history"));
    screen.click(role(Role::MenuItem).named("The last 24 hours"));
    let last_day = Clearing {
        range: TimeRange::LastDay,
        history: true,
        site_data: false,
        cache: false,
    };
    let clear: Command = HistoryCommand::Clear(last_day).into();
    assert_eq!(screen.messages(), [clear]);
    assert!(screen.exists(role(Role::Dialog)));
}

#[test]
fn the_rest_is_asked_only_when_the_end_is_near() {
    let mut screen = history(200, true);
    screen.settle();
    let more: Command = HistoryCommand::LoadMore.into();
    assert!(!screen.messages().contains(&more));
    screen.wheel(page(WEATHER), -2_000.0);
    screen.advance(2_000.0);
    let asked = screen.messages().iter().filter(|it| **it == more);
    assert_eq!(asked.count(), 1);
    screen.set(|browser| assert_eq!(searches(browser).len(), 1));
}

#[test]
fn a_history_without_a_visit_explains_itself() {
    let screen = history(0, false);
    assert!(screen.exists(label("No history yet")));
}
