//! Keeping live folders up to date.

use super::*;
use solstice_domain::time::{DAY, HOUR, MINUTE};

#[test]
fn a_feed_is_read_again_after_its_interval() {
    let mut browser = Browser::new();
    let id = live_folder(&mut browser, &["one", "two"]);
    browser.take_effects();
    browser.advance(29 * MINUTE);
    assert_eq!(fetches(&mut browser), []);
    browser.advance(MINUTE);
    let (ask, request) = only_fetch(&mut browser);
    assert_eq!(request.url, FEED);
    assert!(browser.state().feeds[&id].refreshing);
    answer(
        &mut browser,
        ask,
        page(FEED, feed("The News", &["three", "one"])),
    );
    assert_eq!(titles(&browser, id), ["three", "one"]);
    let refreshed_at = browser.state().feeds[&id].refreshed_at;
    assert_eq!(refreshed_at, Some(browser.now()));
}

#[test]
fn each_folder_has_its_own_interval() {
    let mut browser = Browser::new();
    let slow = live_folder(&mut browser, &["one"]);
    let quick = live_folder(&mut browser, &["one"]);
    browser.arrange(|state| {
        let mut source = state.workspace.folder(slow).unwrap().feed.clone().unwrap();
        source.refresh_minutes = 120;
        state.workspace.set_feed(slow, Some(source)).unwrap();
    });
    browser.advance(HOUR);
    assert!(browser.state().feeds[&quick].refreshing);
    assert!(!browser.state().feeds[&slow].refreshing);
}

#[test]
fn live_folders_are_read_at_launch() {
    let mut browser = Browser::new();
    live_folder(&mut browser, &["one"]);
    let mut browser = browser.relaunch();
    assert_eq!(only_fetch(&mut browser).1.url, FEED);
}

#[test]
fn a_folder_has_one_request_at_a_time() {
    let mut browser = Browser::new();
    let id = live_folder(&mut browser, &["one"]);
    browser.take_effects();
    browser.send(FolderCommand::RefreshFeed(id));
    browser.send(FolderCommand::RefreshFeed(id));
    browser.advance(DAY);
    only_fetch(&mut browser);
}

/// Hours until the next request, ticking every ten minutes.
fn patience(browser: &mut Browser) -> f64 {
    browser.take_effects();
    for tick in 1..=6 * 48 {
        browser.advance(10 * MINUTE);
        if let [(ask, _)] = fetches(browser).as_slice() {
            answer(browser, *ask, Err(FetchError::Status(503)));
            return f64::from(tick) / 6.0;
        }
    }
    panic!("the feed was given up");
}

#[test]
fn a_feed_that_fails_is_asked_less_and_less_but_never_given_up() {
    let mut browser = Browser::new();
    let id = live_folder(&mut browser, &["one"]);
    let waits: Vec<f64> = (0..9).map(|_| patience(&mut browser)).collect();
    assert_eq!(waits, [0.5, 1.0, 2.0, 4.0, 8.0, 16.0, 24.0, 24.0, 24.0]);
    let status = browser.state().feeds[&id];
    assert_eq!(status.problem, Some(FeedProblem::Unreachable));
    assert_eq!(titles(&browser, id), ["one"]);
}

#[test]
fn an_answer_ends_the_punishment() {
    let mut browser = Browser::new();
    let id = live_folder(&mut browser, &["one"]);
    patience(&mut browser);
    patience(&mut browser);
    browser.send(FolderCommand::RefreshFeed(id));
    let (ask, _) = only_fetch(&mut browser);
    answer(&mut browser, ask, page(FEED, feed("The News", &["one"])));
    assert_eq!(browser.state().feeds[&id].problem, None);
    assert!((patience(&mut browser) - 0.5).abs() < f64::EPSILON);
}

#[test]
fn a_clock_set_back_does_not_stop_the_refreshes() {
    let mut browser = Browser::new();
    live_folder(&mut browser, &["one"]);
    browser.take_effects();
    browser.advance(-DAY);
    only_fetch(&mut browser);
}

#[test]
fn the_page_of_an_entry_that_left_is_closed() {
    let mut browser = Browser::new();
    let id = live_folder(&mut browser, &["one", "two"]);
    let gone = browser.state().workspace.tabs_in(id)[1];
    browser.arrange(|state| {
        // Loaded ahead of time, without having been looked at.
        let profile = state.workspace.profiles()[0].id;
        let storage = solstice_application::ports::engine::StorageKind::Persistent(profile);
        let now = solstice_testkit::browser::START;
        let url = "https://news.example/two";
        let live = solstice_application::state::LivePage::new(gone, url, storage, now);
        state.pages.insert(gone, live);
    });
    assert!(browser.engine().page(gone).is_some());
    browser.take_effects();
    browser.send(FolderCommand::RefreshFeed(id));
    let (ask, _) = only_fetch(&mut browser);
    answer(&mut browser, ask, page(FEED, feed("The News", &["one"])));
    assert_eq!(browser.engine().page(gone), None);
}

#[test]
fn a_folder_that_stops_following_keeps_its_tabs_and_asks_nothing_more() {
    let mut browser = Browser::new();
    let id = live_folder(&mut browser, &["one", "two"]);
    browser.take_effects();
    browser.send(FolderCommand::RefreshFeed(id));
    let (ask, _) = only_fetch(&mut browser);
    browser.send(FolderCommand::StopFeed(id));
    answer(&mut browser, ask, page(FEED, feed("The News", &["three"])));
    assert_eq!(folder(&browser, id).feed, None);
    assert_eq!(titles(&browser, id), ["one", "two"]);
    assert!(browser.state().feeds.is_empty());
    browser.advance(DAY);
    assert_eq!(fetches(&mut browser), []);
}

#[test]
fn a_deleted_folder_is_forgotten() {
    let mut browser = Browser::new();
    let id = live_folder(&mut browser, &["one"]);
    let content = FolderContent::Archive;
    browser.send(FolderCommand::Delete {
        folder: id,
        content,
    });
    assert!(browser.state().feeds.is_empty());
    browser.take_effects();
    browser.advance(DAY);
    assert_eq!(fetches(&mut browser), []);
}

#[test]
fn feeds_are_refreshed_while_a_private_window_is_in_front() {
    let mut browser = Browser::new();
    let id = live_folder(&mut browser, &["one"]);
    browser.send(WindowCommand::NewPrivate);
    browser.take_effects();
    browser.advance(HOUR);
    let (ask, _) = only_fetch(&mut browser);
    answer(&mut browser, ask, page(FEED, feed("The News", &["two"])));
    assert_eq!(titles(&browser, id), ["two"]);
}
