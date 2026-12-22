//! The video of a tab that is out of sight.

#![expect(clippy::panic, reason = "a test that goes wrong should stop at once")]

use super::pictures_of;
use crate::stage::situations::{STORY, on_page, open, reading, window_of};
use crate::support::{Screen, screen};
use solstice_application::Command;
use solstice_application::features::browsing::PageCommand;
use solstice_application::features::media::MiniPlayerCommand;
use solstice_application::features::windows::WindowCommand;
use solstice_domain::ids::TabId;
use solstice_domain::layout::{Corner, MINI_PLAYER_MAX, MINI_PLAYER_MIN};
use solstice_domain::page::MediaState;
use solstice_testkit::browser::Browser;
use solstice_ui::prelude::{Key, Modifiers, Role};
use solstice_ui::testing::{Query, button, role};

const FILM: &str = "A walk in Alfama";

fn film(playing: bool) -> Option<MediaState> {
    Some(MediaState {
        playing,
        title: FILM.into(),
        has_video: true,
        ..MediaState::default()
    })
}

/// The film of a tab goes on in the corner while another tab is read.
pub(super) fn watching(playing: bool) -> (Browser, TabId) {
    let (mut browser, tab) = reading();
    on_page(&mut browser, tab, |page| page.media = film(playing));
    open(
        &mut browser,
        "https://maps.example.org/",
        "Map of the old town",
    );
    browser.send(MiniPlayerCommand::Show(tab));
    (browser, tab)
}

fn player() -> Query {
    role(Role::Group).named(format!("Mini player: {FILM}"))
}

fn within(name: &str) -> Query {
    button(name).within(player())
}

/// Goes there with the keyboard, backwards: the page before the player keeps Tab for itself.
fn reach(screen: &mut Screen, control: impl Into<Query>) {
    let control = control.into();
    let back = Modifiers {
        shift: true,
        ..Modifiers::NONE
    };
    for _ in 0..8 {
        screen.press_key((back, Key::Tab));
        if screen.is_focused(&control) {
            return;
        }
    }
    panic!("the keyboard does not get there: {}", screen.dump());
}

fn corner(screen: &Screen) -> Option<Corner> {
    screen
        .state()
        .state()
        .mini_player
        .map(|player| player.corner)
}

fn width(screen: &Screen) -> f32 {
    screen.bounds(player()).width
}

#[test]
fn the_page_goes_on_in_a_corner() {
    let (browser, tab) = watching(true);
    let card = browser.state().layout(browser.window()).card;
    let mut screen = screen(browser);
    screen.settle();
    let shown = screen.bounds(player());
    assert!(shown.x > card.x && shown.x + shown.width < card.x + card.width);
    assert!(shown.y > card.y && shown.y + shown.height < card.y + card.height);
    assert_eq!(pictures_of(&screen, tab), [shown]);
}

#[test]
fn its_buttons_wait_for_the_pointer_or_the_keyboard() {
    let (browser, _) = watching(true);
    let mut screen = screen(browser);
    screen.settle();
    let hidden = screen.scene().commands.len();
    screen.hover(player());
    screen.settle();
    let hovered = screen.scene().commands.len();
    screen.leave();
    screen.settle();
    assert!(hovered > hidden);
    assert_eq!(screen.scene().commands.len(), hidden);
    reach(&mut screen, within("Pause"));
    screen.settle();
    assert!(screen.scene().commands.len() > hidden);
}

#[test]
fn it_pauses_and_resumes() {
    for (playing, name) in [(true, "Pause"), (false, "Play")] {
        let (browser, tab) = watching(playing);
        let mut screen = screen(browser);
        screen.click(within(name));
        let toggle = Command::Page(tab, PageCommand::TogglePlayback);
        assert_eq!(screen.messages(), [toggle]);
    }
}

#[test]
fn it_goes_back_to_its_tab() {
    let ways: [fn(&mut Screen); 2] = [
        |screen| screen.click(within("Back to the tab")),
        |screen| screen.double_click(player()),
    ];
    for back in ways {
        let (browser, tab) = watching(true);
        let mut screen = screen(browser);
        screen.settle();
        back(&mut screen);
        screen.settle();
        assert_eq!(screen.state().active_tab(), Some(tab));
        assert!(!screen.exists(player()));
    }
}

#[test]
fn closing_it_leaves_the_tab_where_it_is() {
    let (browser, _) = watching(true);
    let other = browser.active_tab();
    let mut screen = screen(browser);
    screen.click(within("Close the mini player"));
    screen.settle();
    assert_eq!(screen.messages(), [MiniPlayerCommand::Close.into()]);
    assert_eq!(screen.state().active_tab(), other);
    assert!(!screen.exists(player()));
}

#[test]
fn it_goes_to_the_corner_it_is_carried_to() {
    let (browser, _) = watching(true);
    let mut screen = screen(browser);
    screen.settle();
    assert_eq!(corner(&screen), Some(Corner::BottomRight));
    screen.drag_by(player(), -600.0, -20.0);
    assert_eq!(corner(&screen), Some(Corner::BottomLeft));
    screen.settle();
    screen.drag_by(player(), 20.0, -500.0);
    assert_eq!(corner(&screen), Some(Corner::TopLeft));
}

#[test]
fn carrying_it_does_not_disturb_what_plays() {
    let (browser, _) = watching(true);
    let mut screen = screen(browser);
    screen.settle();
    screen.drag_by(player(), -600.0, -20.0);
    let messages = screen.messages();
    let [Command::MiniPlayer(MiniPlayerCommand::Drop { .. })] = messages else {
        panic!("only a drop: {messages:?}");
    };
}

#[test]
fn its_inner_corner_resizes_it_and_the_outer_one_stays() {
    let (browser, _) = watching(true);
    let mut screen = screen(browser);
    screen.settle();
    let before = screen.bounds(player());
    screen.drag_by("Size of the mini player", -60.0, -10.0);
    screen.settle();
    let after = screen.bounds(player());
    assert!((after.width - before.width - 60.0).abs() < 2.0, "{after:?}");
    let right = |rect: solstice_ui::scene::Rect| rect.x + rect.width;
    let bottom = |rect: solstice_ui::scene::Rect| rect.y + rect.height;
    assert!((right(after) - right(before)).abs() < 0.5);
    assert!((bottom(after) - bottom(before)).abs() < 0.5);
}

#[test]
fn it_keeps_a_reasonable_size() {
    let (browser, _) = watching(true);
    let mut screen = screen(browser);
    screen.settle();
    screen.drag_by("Size of the mini player", 900.0, 0.0);
    screen.settle();
    assert!((width(&screen) - MINI_PLAYER_MIN.width).abs() < 0.5);
    screen.drag_by("Size of the mini player", -900.0, 0.0);
    screen.settle();
    assert!((width(&screen) - MINI_PLAYER_MAX.width).abs() < 0.5);
}

#[test]
fn arrows_resize_it_too() {
    let (browser, _) = watching(true);
    let mut screen = screen(browser);
    screen.settle();
    let before = width(&screen);
    reach(&mut screen, "Size of the mini player");
    screen.press_key(Key::ArrowLeft);
    screen.settle();
    let wider = width(&screen);
    screen.press_key(Key::ArrowRight);
    screen.settle();
    assert!(wider > before + 5.0, "the arrow follows the corner");
    assert!((width(&screen) - before).abs() < 0.5);
}

#[test]
fn it_is_in_one_window_only() {
    let (mut browser, _) = watching(true);
    let first = browser.window_id();
    browser.send(WindowCommand::New);
    let second = browser.window_id();
    browser.arrange(|state| state.mini_player.as_mut().unwrap().window = first);
    assert!(window_of(watching(true).0, first).exists(player()));
    assert!(window_of(browser, second).find_all(player()).is_empty());
}

#[test]
fn without_a_word_from_the_page_it_has_the_name_of_the_tab() {
    let (mut browser, tab) = watching(true);
    on_page(&mut browser, tab, |page| {
        if let Some(media) = &mut page.media {
            media.title.clear();
        }
    });
    let screen = screen(browser);
    assert!(screen.exists(role(Role::Group).named("Mini player: Three days in Lisbon")));
    assert_eq!(screen.state().state().address(tab), Some(STORY));
}
