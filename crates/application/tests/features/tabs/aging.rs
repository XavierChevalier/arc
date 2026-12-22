//! Tabs nobody looks at leave the memory, then the sidebar.

use super::{PAGE, archive, items, today};
use solstice_application::features::browsing::PageCommand;
use solstice_application::features::splits::SplitCommand;
use solstice_application::features::tabs::TabCommand;
use solstice_application::ports::engine::{EngineEvent, EngineRequest, RequestId};
use solstice_application::{Command, Effect, Event};
use solstice_domain::ids::TabId;
use solstice_domain::page::MediaState;
use solstice_domain::time::{DAY, HOUR, MINUTE, SECOND};
use solstice_domain::workspace::{ArchiveReason, SplitSide};
use solstice_testkit::browser::Browser;

fn play(browser: &mut Browser, tab: TabId, playing: bool) {
    let media = Some(MediaState {
        playing,
        ..MediaState::default()
    });
    browser.report(EngineEvent::MediaChanged { tab, media });
}

/// Something that plays in a tab the user left for another one.
fn listen_to(browser: &mut Browser) -> TabId {
    let radio = browser.open("https://radio.example/");
    play(browser, radio, true);
    browser.open(PAGE);
    radio
}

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
    play(&mut browser, video, true);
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
fn a_tab_with_unsaved_changes_is_not_archived_by_age() {
    let mut browser = Browser::new();
    let form = browser.open("https://form.example/");
    let shown = browser.open(PAGE);
    browser.leave_unsaved(form);
    browser.advance(2 * DAY);
    assert_eq!(today(&browser), items([shown, form]));
    assert!(browser.engine().page(form).is_some());
    assert_eq!(browser.active_tab(), Some(shown));
}

#[test]
fn a_tab_that_objected_is_asked_again_after_as_long() {
    let mut browser = Browser::new();
    browser.arrange(|state| state.settings.discard_after_minutes = 0);
    let form = browser.open("https://form.example/");
    browser.open(PAGE);
    browser.leave_unsaved(form);
    browser.advance(13 * HOUR);
    browser.take_effects();
    let close = Effect::Engine(EngineRequest::Close { tab: form });
    browser.advance(11 * HOUR);
    assert!(!browser.take_effects().contains(&close));
    browser.advance(2 * HOUR);
    assert!(browser.take_effects().contains(&close));
}

#[test]
fn a_split_stays_whole_while_one_of_its_pages_has_unsaved_changes() {
    let mut browser = Browser::new();
    let form = browser.open("https://form.example/");
    let source = browser.open("https://source.example/");
    browser.send(SplitCommand::With {
        target: form.into(),
        tab: source,
        side: SplitSide::Right,
    });
    let split = browser.state().workspace.row_of(form);
    let shown = browser.open(PAGE);
    browser.leave_unsaved(form);
    browser.advance(2 * DAY);
    assert_eq!(today(&browser), [shown.into(), split]);
    assert_eq!(browser.state().workspace.tabs_in(split), [form, source]);
}

#[test]
fn a_page_that_waits_for_an_answer_is_not_archived_by_age() {
    let mut browser = Browser::new();
    let asking = browser.open("https://asking.example/");
    browser.open(PAGE);
    browser.report(EngineEvent::AuthenticationAsked {
        request: RequestId(1),
        tab: asking,
        url: "https://asking.example/".into(),
        embedded: false,
        host: "asking.example".into(),
        realm: String::new(),
        proxy: false,
    });
    browser.advance(2 * DAY);
    assert_eq!(archive(&browser), []);
    assert!(browser.engine().page(asking).is_some());
}

#[test]
fn what_stops_playing_does_not_leave_the_memory_at_once() {
    let mut browser = Browser::new();
    let radio = listen_to(&mut browser);
    browser.advance(3 * HOUR);
    // The silence between two songs.
    play(&mut browser, radio, false);
    browser.advance(5 * SECOND);
    assert!(browser.engine().page(radio).is_some());
    browser.advance(HOUR);
    assert!(browser.engine().page(radio).is_none());
}

#[test]
fn what_the_user_paused_stays_in_memory() {
    let mut browser = Browser::new();
    let radio = listen_to(&mut browser);
    browser.advance(2 * HOUR);
    browser.send(Command::Page(radio, PageCommand::TogglePlayback));
    play(&mut browser, radio, false);
    browser.advance(3 * HOUR);
    assert!(browser.engine().page(radio).is_some());
}

#[test]
fn a_tab_listened_to_for_days_is_young_when_the_sound_stops() {
    let mut browser = Browser::new();
    let radio = listen_to(&mut browser);
    browser.advance(3 * DAY);
    play(&mut browser, radio, false);
    browser.advance(11 * HOUR);
    assert_eq!(archive(&browser), []);
    browser.advance(2 * HOUR);
    assert_eq!(archive(&browser), [radio]);
}

#[test]
fn a_tab_that_plays_is_not_saved_at_every_tick() {
    let mut browser = Browser::new();
    listen_to(&mut browser);
    browser.advance(HOUR);
    let before = browser.state().workspace.revision();
    browser.advance(MINUTE);
    assert_eq!(browser.state().workspace.revision(), before);
}

#[test]
fn tabs_that_expire_together_keep_their_order_in_the_archive() {
    let mut browser = Browser::new();
    let below = browser.open("https://below.example/");
    let above = browser.open("https://above.example/");
    browser.open(PAGE);
    browser.advance(2 * DAY);
    assert_eq!(archive(&browser), [above, below]);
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
