//! Tabs nobody looks at leave the memory, then the sidebar.

use super::{PAGE, archive, items, today};
use solstice_application::features::splits::SplitCommand;
use solstice_application::features::tabs::TabCommand;
use solstice_application::ports::engine::{EngineEvent, EngineRequest};
use solstice_application::{Effect, Event};
use solstice_domain::page::MediaState;
use solstice_domain::time::{DAY, HOUR, MINUTE};
use solstice_domain::workspace::{ArchiveReason, SplitSide};
use solstice_testkit::browser::Browser;

#[test]
fn a_tab_left_idle_goes_to_the_archive_and_the_one_on_screen_stays() {
    let mut browser = Browser::new();
    let idle = browser.open("https://idle.example/");
    let shown = browser.open(PAGE);
    browser.advance(2 * DAY);
    assert_eq!(today(&browser), items([shown]));
    let entry = &browser.state().workspace.archive()[0];
    assert_eq!((entry.tab.id, entry.reason), (idle, ArchiveReason::Expired));
    assert_eq!(browser.engine().open_pages(), [shown]);
}

#[test]
fn a_tab_that_plays_sound_does_not_expire() {
    let mut browser = Browser::new();
    let radio = browser.open("https://radio.example/");
    browser.report(EngineEvent::AudibleChanged {
        tab: radio,
        audible: true,
    });
    browser.open(PAGE);
    browser.advance(2 * DAY);
    assert_eq!(archive(&browser), []);
    assert!(browser.engine().page(radio).is_some());
}

#[test]
fn every_pane_on_screen_is_spared() {
    let mut browser = Browser::new();
    let left = browser.open("https://left.example/");
    let right = browser.open("https://right.example/");
    let side = SplitSide::Right;
    browser.send(SplitCommand::With {
        target: left.into(),
        tab: right,
        side,
    });
    browser.advance(2 * DAY);
    assert_eq!(archive(&browser), []);
    assert_eq!(browser.engine().open_pages(), [left, right]);
}

#[test]
fn a_tab_watched_for_days_is_young_when_the_user_leaves_it() {
    let mut browser = Browser::new();
    let watched = browser.open("https://watched.example/");
    browser.advance(3 * DAY);
    let other = browser.open(PAGE);
    browser.advance(HOUR);
    assert_eq!(today(&browser), items([other, watched]));
}

#[test]
fn a_page_not_seen_for_an_hour_leaves_the_memory_but_not_the_sidebar() {
    let mut browser = Browser::new();
    let tab = browser.open(PAGE);
    let shown = browser.open("https://shown.example/");
    browser.advance(59 * MINUTE);
    assert_eq!(browser.engine().open_pages(), [tab, shown]);
    browser.advance(MINUTE);
    assert_eq!(browser.engine().open_pages(), [shown]);
    assert_eq!(today(&browser), items([shown, tab]));
}

#[test]
fn pages_stay_in_memory_when_the_user_wants_it() {
    let mut browser = Browser::new();
    browser.arrange(|state| state.settings.discard_after_minutes = 0);
    let tab = browser.open(PAGE);
    browser.open("https://shown.example/");
    browser.advance(10 * HOUR);
    assert!(browser.engine().page(tab).is_some());
}

#[test]
fn a_page_that_plays_or_loads_stays_in_memory() {
    let mut browser = Browser::new();
    let video = browser.open("https://video.example/");
    browser.report(EngineEvent::MediaChanged {
        tab: video,
        media: Some(MediaState {
            playing: true,
            ..MediaState::default()
        }),
    });
    let slow = browser.open("https://slow.example/");
    browser.report(EngineEvent::LoadingChanged {
        tab: slow,
        loading: true,
        can_go_back: false,
        can_go_forward: false,
    });
    let shown = browser.open(PAGE);
    browser.advance(2 * HOUR);
    assert_eq!(browser.engine().open_pages(), [video, slow, shown]);
}

#[test]
fn a_page_with_unsaved_changes_stays_in_memory_without_disturbing_the_user() {
    let mut browser = Browser::new();
    let form = browser.open("https://form.example/");
    let shown = browser.open(PAGE);
    browser.leave_unsaved(form);
    browser.advance(HOUR);
    assert!(browser.engine().page(form).is_some());
    assert_eq!(browser.active_tab(), Some(shown));
    assert_eq!(browser.state().prompts, []);
    // It is asked again after as long, not at every tick.
    browser.take_effects();
    browser.advance(MINUTE);
    let close = Effect::Engine(EngineRequest::Close { tab: form });
    assert!(!browser.take_effects().contains(&close));
}

#[test]
fn time_passing_saves_nothing_by_itself() {
    let mut browser = Browser::new();
    browser.open("https://one.example/");
    browser.open(PAGE);
    let before = browser.state().workspace.revision();
    browser.handle(Event::Tick);
    browser.advance(MINUTE);
    assert_eq!(browser.state().workspace.revision(), before);
}

#[test]
fn unloading_the_tab_on_screen_shows_another_one() {
    let mut browser = Browser::new();
    let first = browser.open("https://one.example/");
    let second = browser.open(PAGE);
    browser.send(TabCommand::Unload(second));
    assert_eq!(browser.active_tab(), Some(first));
    assert_eq!(browser.engine().open_pages(), [first]);
    assert_eq!(today(&browser), items([second, first]));
}
