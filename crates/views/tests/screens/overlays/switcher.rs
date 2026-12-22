//! Going through the recent tabs while a key is held.

use super::{is_inside, pictures_of};
use crate::stage::situations::{STORY, open};
use crate::support::{Screen, read_out, screen};
use solstice_application::Command;
use solstice_application::features::switcher::SwitcherCommand;
use solstice_domain::ids::TabId;
use solstice_testkit::browser::{Browser, WINDOW};
use solstice_ui::prelude::{Key, Role};
use solstice_ui::scene::Rect;
use solstice_ui::testing::{Query, role};

const TITLES: [&str; 3] = ["Three days in Lisbon", "Map of the old town", "Tram 28"];

/// The switcher over three tabs, the last of which is on screen. The one before it is chosen.
pub(super) fn three_tabs() -> (Browser, [TabId; 3]) {
    let mut browser = Browser::new();
    let urls = [STORY, "https://maps.example.org/", "https://tram.example/"];
    let tabs = [0, 1, 2].map(|index| open(&mut browser, urls[index], TITLES[index]));
    browser.send(SwitcherCommand::Next);
    (browser, tabs)
}

fn switching() -> (Screen, [TabId; 3]) {
    let (browser, tabs) = three_tabs();
    let mut screen = screen(browser);
    screen.settle();
    (screen, tabs)
}

fn board() -> Query {
    role(Role::ListBox).named("Recent tabs")
}

fn cards(screen: &Screen) -> Vec<String> {
    let cards = screen.find_all(role(Role::ListBoxOption).within(board()));
    cards.into_iter().map(|card| card.name).collect()
}

fn chosen(screen: &Screen) -> String {
    let cards = screen.find_all(role(Role::ListBoxOption).within(board()));
    let mut chosen = cards.into_iter().filter(|card| card.selected);
    let one = chosen.next().map(|card| card.name);
    assert!(chosen.next().is_none(), "only one is chosen");
    one.unwrap_or_default()
}

#[test]
fn the_most_recent_tabs_come_first_and_the_previous_one_is_chosen() {
    let (screen, _) = switching();
    let [first, second, third] = TITLES;
    assert_eq!(cards(&screen), [third, second, first]);
    assert_eq!(chosen(&screen), second);
}

#[test]
fn every_page_shows_its_live_picture() {
    let (screen, tabs) = switching();
    for (tab, title) in tabs.iter().zip(TITLES) {
        let card = screen.bounds(role(Role::ListBoxOption).named(title).within(board()));
        let pictures = pictures_of(&screen, *tab);
        let shown = pictures.iter().any(|picture| is_inside(*picture, card));
        assert!(shown, "{title}: {pictures:?} in {card:?}");
    }
}

#[test]
fn arrows_go_round_the_tabs() {
    let (mut screen, _) = switching();
    let [first, second, third] = TITLES;
    for expected in [first, third, second] {
        screen.press_key(Key::ArrowRight);
        assert_eq!(chosen(&screen), expected);
    }
    screen.press_key(Key::ArrowLeft);
    assert_eq!(chosen(&screen), third);
}

#[test]
fn enter_opens_the_chosen_tab() {
    let (mut screen, tabs) = switching();
    screen.press_key(Key::Enter);
    screen.settle();
    assert_eq!(screen.state().active_tab(), Some(tabs[1]));
    assert!(!screen.exists(board()));
}

#[test]
fn a_press_on_a_card_opens_its_tab() {
    let (mut screen, tabs) = switching();
    screen.click(role(Role::ListBoxOption).named(TITLES[0]).within(board()));
    let choose = SwitcherCommand::Choose(tabs[0]);
    assert_eq!(screen.messages(), [Command::from(choose)]);
    assert_eq!(screen.state().active_tab(), Some(tabs[0]));
}

#[test]
fn escape_and_a_press_elsewhere_change_nothing() {
    let ways: [fn(&mut Screen); 2] = [
        |screen| {
            screen.press_key(Key::Escape);
        },
        |screen| screen.click_at(WINDOW.width / 2.0, 40.0),
    ];
    for leave in ways {
        let (mut screen, tabs) = switching();
        leave(&mut screen);
        assert_eq!(screen.messages(), [Command::from(SwitcherCommand::Cancel)]);
        screen.settle();
        assert_eq!(screen.state().active_tab(), Some(tabs[2]));
        assert!(!screen.exists(board()));
    }
}

#[test]
fn many_tabs_stay_in_the_window() {
    let mut browser = Browser::new();
    for index in 0..24 {
        let url = format!("https://site-{index}.example/");
        open(
            &mut browser,
            &url,
            "A title that is much longer than the card it is on",
        );
    }
    browser.send(SwitcherCommand::Next);
    let mut screen = screen(browser);
    screen.settle();
    let window = Rect::new(0.0, 0.0, WINDOW.width, WINDOW.height);
    let board = screen.bounds(board());
    assert!(is_inside(board, window), "{board:?}");
    for card in screen.find_all(role(Role::ListBoxOption)) {
        assert!(is_inside(card.bounds, board), "{:?}", card.bounds);
    }
}

#[test]
fn a_screen_reader_says_the_tab_the_keys_come_to() {
    let (mut screen, _) = switching();
    let [first, second, _] = TITLES;
    assert_eq!(read_out(&mut screen), second);
    screen.press_key(Key::ArrowRight);
    assert_eq!(read_out(&mut screen), first);
}
