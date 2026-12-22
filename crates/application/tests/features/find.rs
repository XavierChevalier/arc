//! Finding words in a page.

#![expect(
    clippy::unwrap_used,
    reason = "a test that goes wrong should stop at once"
)]

use solstice_application::Effect;
use solstice_application::features::find::FindCommand;
use solstice_application::features::preview::PreviewCommand;
use solstice_application::ports::engine::{EngineEvent, EngineRequest};
use solstice_domain::ids::TabId;
use solstice_domain::page::FindState;
use solstice_testkit::browser::Browser;

fn with_bar() -> (Browser, TabId) {
    let mut browser = Browser::new();
    let tab = browser.open("https://example.com/");
    browser.send(FindCommand::Open);
    browser.take_effects();
    (browser, tab)
}

fn bar(browser: &Browser, tab: TabId) -> Option<FindState> {
    browser.state().page(tab).unwrap().page.find.clone()
}

fn search(browser: &mut Browser, words: &str) {
    browser.send(FindCommand::SetQuery(words.into()));
}

fn find(tab: TabId, query: &str, forward: bool, next: bool) -> Effect {
    let query = query.into();
    Effect::Engine(EngineRequest::Find {
        tab,
        query,
        forward,
        next,
    })
}

fn found(browser: &mut Browser, tab: TabId, current: u32, total: u32) {
    browser.report(EngineEvent::FindProgress {
        tab,
        current,
        total,
    });
}

#[test]
fn the_bar_opens_empty_and_keeps_its_words_when_opened_again() {
    let (mut browser, tab) = with_bar();
    assert_eq!(bar(&browser, tab), Some(FindState::default()));
    search(&mut browser, "sun");
    browser.send(FindCommand::Open);
    assert_eq!(bar(&browser, tab).unwrap().query, "sun");
}

#[test]
fn words_are_searched_as_they_are_typed() {
    let (mut browser, tab) = with_bar();
    search(&mut browser, "su");
    search(&mut browser, "sun");
    let searches = [find(tab, "su", true, false), find(tab, "sun", true, false)];
    assert_eq!(browser.take_effects(), searches);
    found(&mut browser, tab, 1, 3);
    let state = bar(&browser, tab).unwrap();
    assert_eq!((state.current, state.total), (1, 3));
}

#[test]
fn the_user_goes_from_match_to_match_in_both_directions() {
    let (mut browser, tab) = with_bar();
    search(&mut browser, "sun");
    browser.take_effects();
    browser.send(FindCommand::Next);
    browser.send(FindCommand::Previous);
    let steps = [find(tab, "sun", true, true), find(tab, "sun", false, true)];
    assert_eq!(browser.take_effects(), steps);
}

#[test]
fn erasing_the_words_clears_the_highlights_and_the_counts() {
    let (mut browser, tab) = with_bar();
    search(&mut browser, "sun");
    found(&mut browser, tab, 1, 3);
    browser.take_effects();
    search(&mut browser, "");
    let stop = Effect::Engine(EngineRequest::StopFinding { tab });
    assert_eq!(browser.take_effects(), [stop]);
    // Counts of the words that are gone may still arrive.
    found(&mut browser, tab, 2, 3);
    assert_eq!(bar(&browser, tab), Some(FindState::default()));
}

#[test]
fn closing_the_bar_clears_the_highlights_once() {
    let (mut browser, tab) = with_bar();
    search(&mut browser, "sun");
    browser.take_effects();
    browser.send(FindCommand::Close);
    let stop = Effect::Engine(EngineRequest::StopFinding { tab });
    assert_eq!(browser.take_effects(), [stop]);
    assert_eq!(bar(&browser, tab), None);
    browser.send(FindCommand::Close);
    assert_eq!(browser.take_effects(), []);
}

#[test]
fn asking_for_the_next_match_opens_a_closed_bar() {
    let mut browser = Browser::new();
    let tab = browser.open("https://example.com/");
    browser.send(FindCommand::Next);
    assert_eq!(bar(&browser, tab), Some(FindState::default()));
}

#[test]
fn every_tab_has_its_own_bar() {
    let (mut browser, tab) = with_bar();
    let other = browser.open("https://example.org/");
    assert_eq!(bar(&browser, other), None);
    browser.activate(tab);
    assert!(bar(&browser, tab).is_some());
}

#[test]
fn there_is_nothing_to_find_in_a_page_that_failed() {
    let mut browser = Browser::new();
    let tab = browser.open("https://example.com/");
    browser.report(EngineEvent::Crashed { tab });
    browser.send(FindCommand::Open);
    assert_eq!(bar(&browser, tab), None);
}

#[test]
fn over_a_preview_the_words_are_looked_for_in_the_preview() {
    let mut browser = Browser::new();
    let below = browser.open("https://example.com/");
    let url = "https://link.example/".into();
    browser.send(PreviewCommand::Open { url });
    let floating = browser.window().preview.unwrap().tab;
    browser.take_effects();
    browser.send(FindCommand::Open);
    search(&mut browser, "sun");
    assert_eq!(bar(&browser, floating).unwrap().query, "sun");
    assert_eq!(bar(&browser, below), None);
    assert_eq!(browser.take_effects(), [find(floating, "sun", true, false)]);
    browser.send(FindCommand::Close);
    assert_eq!(bar(&browser, floating), None);
}
