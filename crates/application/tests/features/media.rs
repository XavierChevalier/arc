//! The sound of tabs, and the mini player.

use solstice_application::features::browsing::PageCommand;
use solstice_application::features::media::MiniPlayerCommand;
use solstice_application::features::tabs::TabCommand;
use solstice_application::features::windows::WindowCommand;
use solstice_application::ports::engine::{EngineEvent, EngineRequest};
use solstice_application::{Command, Effect};
use solstice_domain::geometry::{Point, Rect};
use solstice_domain::ids::{TabId, WindowId};
use solstice_domain::layout::{Corner, MINI_PLAYER_MAX, MINI_PLAYER_MIN};
use solstice_domain::page::MediaState;
use solstice_testkit::browser::Browser;

const STILL: Point = Point::new(0.0, 0.0);

fn film(playing: bool) -> MediaState {
    MediaState {
        playing,
        title: "Dawn".into(),
        artist: String::new(),
        has_video: true,
        aspect_ratio: Some(16.0 / 9.0),
    }
}

fn media(browser: &mut Browser, tab: TabId, media: Option<MediaState>) {
    browser.report(EngineEvent::MediaChanged { tab, media });
}

/// A film in a tab that the user just left for another one.
fn leave_a_film() -> (Browser, TabId, TabId) {
    let mut browser = Browser::new();
    let tab = browser.open("https://film.example/");
    media(&mut browser, tab, Some(film(true)));
    let other = browser.open("https://other.example/");
    (browser, tab, other)
}

fn in_player(browser: &Browser) -> Option<TabId> {
    browser.state().mini_player.map(|player| player.tab)
}

#[test]
fn a_tab_that_makes_noise_is_known() {
    let mut browser = Browser::new();
    let tab = browser.open("https://radio.example/");
    browser.report(EngineEvent::AudibleChanged { tab, audible: true });
    assert!(browser.state().page(tab).unwrap().page.audible);
    browser.report(EngineEvent::AudibleChanged {
        tab,
        audible: false,
    });
    assert!(!browser.state().page(tab).unwrap().page.audible);
}

#[test]
fn a_film_follows_the_user_in_the_corner_of_the_window() {
    let (browser, tab, other) = leave_a_film();
    assert_eq!(in_player(&browser), Some(tab));
    let page = browser.engine().page(tab).unwrap();
    assert!(page.visible && page.video_only);
    let rect = browser.state().mini_player_rect().unwrap();
    assert_eq!(
        (page.size.width, page.size.height),
        (rect.width, rect.height)
    );
    assert_eq!(browser.active_tab(), Some(other));
}

#[test]
fn only_a_video_that_plays_follows_the_user() {
    let song = MediaState {
        has_video: false,
        ..film(true)
    };
    for quiet in [film(false), song] {
        let mut browser = Browser::new();
        let tab = browser.open("https://film.example/");
        media(&mut browser, tab, Some(quiet));
        browser.open("https://other.example/");
        assert_eq!(in_player(&browser), None);
    }
}

#[test]
fn the_player_does_not_come_by_itself_when_the_user_does_not_want_it() {
    let mut browser = Browser::new();
    browser.arrange(|state| state.settings.auto_mini_player = false);
    let tab = browser.open("https://film.example/");
    media(&mut browser, tab, Some(film(true)));
    browser.open("https://other.example/");
    assert_eq!(in_player(&browser), None);
    browser.send(MiniPlayerCommand::Show(tab));
    assert_eq!(in_player(&browser), Some(tab));
}

#[test]
fn the_player_goes_when_the_tab_comes_back() {
    let (mut browser, tab, _) = leave_a_film();
    browser.activate(tab);
    assert_eq!(in_player(&browser), None);
    assert!(!browser.engine().page(tab).unwrap().video_only);
}

#[test]
fn the_player_goes_when_the_video_ends_or_leaves_the_page() {
    for end in [Some(film(false)), None] {
        let (mut browser, tab, _) = leave_a_film();
        media(&mut browser, tab, end);
        assert_eq!(in_player(&browser), None);
        assert!(!browser.engine().page(tab).unwrap().visible);
    }
}

#[test]
fn the_player_stays_while_the_user_pauses_the_film() {
    let (mut browser, tab, _) = leave_a_film();
    browser.send(Command::Page(tab, PageCommand::TogglePlayback));
    media(&mut browser, tab, Some(film(false)));
    assert_eq!(in_player(&browser), Some(tab));
    browser.send(Command::Page(tab, PageCommand::TogglePlayback));
    media(&mut browser, tab, Some(film(true)));
    media(&mut browser, tab, Some(film(false)));
    assert_eq!(in_player(&browser), None);
}

#[test]
fn the_player_goes_with_its_tab() {
    let (mut browser, tab, _) = leave_a_film();
    browser.send(TabCommand::Close(tab.into()));
    assert_eq!(in_player(&browser), None);
    assert!(browser.engine().page(tab).is_none());
}

#[test]
fn closing_the_player_pauses_the_film() {
    let (mut browser, tab, _) = leave_a_film();
    browser.take_effects();
    browser.send(MiniPlayerCommand::Close);
    assert_eq!(in_player(&browser), None);
    let pause = Effect::Engine(EngineRequest::TogglePlayback { tab });
    assert!(browser.take_effects().contains(&pause));
}

#[test]
fn closing_the_player_does_not_start_a_paused_film_again() {
    let (mut browser, tab, _) = leave_a_film();
    browser.send(Command::Page(tab, PageCommand::TogglePlayback));
    media(&mut browser, tab, Some(film(false)));
    browser.take_effects();
    browser.send(MiniPlayerCommand::Close);
    let toggle = Effect::Engine(EngineRequest::TogglePlayback { tab });
    assert!(!browser.take_effects().contains(&toggle));
}

#[test]
fn the_player_leads_back_to_its_tab() {
    let (mut browser, tab, _) = leave_a_film();
    browser.send(MiniPlayerCommand::Return);
    assert_eq!(browser.active_tab(), Some(tab));
    assert_eq!(in_player(&browser), None);
}

#[test]
fn the_player_rests_in_the_corner_it_is_thrown_to() {
    let (mut browser, tab, _) = leave_a_film();
    let card = browser.state().layout(browser.window()).card;
    let player = Rect::new(card.x + 20.0, card.y + 20.0, 300.0, 168.0);
    browser.send(MiniPlayerCommand::Drop {
        player,
        velocity: STILL,
    });
    assert_eq!(browser.state().mini_player.unwrap().corner, Corner::TopLeft);
    // It is found again where the user left it.
    browser.activate(tab);
    browser.open("https://third.example/");
    let velocity = Point::new(9_000.0, 0.0);
    browser.send(MiniPlayerCommand::Drop { player, velocity });
    assert_eq!(
        browser.state().mini_player.unwrap().corner,
        Corner::TopRight
    );
}

#[test]
fn the_player_is_resized_within_limits() {
    let (mut browser, _, _) = leave_a_film();
    let width = |browser: &Browser| browser.state().mini_player_rect().unwrap().width;
    browser.send(MiniPlayerCommand::Resize(300.0));
    assert!((width(&browser) - 300.0).abs() < 0.5);
    browser.send(MiniPlayerCommand::Resize(5_000.0));
    assert!((width(&browser) - MINI_PLAYER_MAX.width).abs() < 0.5);
    browser.send(MiniPlayerCommand::Resize(1.0));
    assert!((width(&browser) - MINI_PLAYER_MIN.width).abs() < 0.5);
    browser.send(MiniPlayerCommand::Resize(f32::NAN));
    assert!((width(&browser) - MINI_PLAYER_MIN.width).abs() < 0.5);
}

#[test]
fn the_player_moves_to_another_window_when_its_own_closes() {
    let (mut browser, tab, _) = leave_a_film();
    let first = browser.window_id();
    browser.send(WindowCommand::New);
    let second = browser.window_id();
    browser.send_from(first, WindowCommand::Close);
    let player = browser.state().mini_player.unwrap();
    assert_eq!((player.tab, player.window), (tab, second));
}

#[test]
fn a_private_film_never_shows_in_an_ordinary_window() {
    let mut browser = Browser::new();
    browser.send(WindowCommand::NewPrivate);
    let private = browser.window_id();
    let tab = browser.open("https://film.example/");
    media(&mut browser, tab, Some(film(true)));
    browser.open("https://other.example/");
    assert_eq!(browser.state().mini_player.unwrap().window, private);
    browser.send(WindowCommand::Close);
    assert_eq!(browser.state().mini_player, None);
}

/// A film on screen in one window, asked for from another one.
fn watch_from_another_window(browser: &mut Browser, film_tab: TabId) -> WindowId {
    browser.send(WindowCommand::New);
    let here = browser.window_id();
    browser.open("https://here.example/");
    browser.send(MiniPlayerCommand::Show(film_tab));
    here
}

#[test]
fn a_film_shown_in_another_window_comes_to_the_one_where_it_is_wanted() {
    let mut browser = Browser::new();
    let there = browser.window_id();
    let before = browser.open("https://other.example/");
    let tab = browser.open("https://film.example/");
    media(&mut browser, tab, Some(film(true)));
    let here = watch_from_another_window(&mut browser, tab);
    let player = browser.state().mini_player.unwrap();
    assert_eq!((player.tab, player.window), (tab, here));
    let there = browser.state().window(there).unwrap();
    assert_eq!(browser.state().active_tab(there), Some(before));
}

#[test]
fn a_film_that_cannot_leave_its_window_brings_it_to_the_front() {
    let mut browser = Browser::new();
    let there = browser.window_id();
    let tab = browser.open("https://film.example/");
    media(&mut browser, tab, Some(film(true)));
    watch_from_another_window(&mut browser, tab);
    assert_eq!(in_player(&browser), None);
    assert_eq!(browser.window_id(), there);
}
