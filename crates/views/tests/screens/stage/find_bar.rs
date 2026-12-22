//! Searching in the page.

use super::situations::{on_page, reading};
use crate::support::{Screen, screen};
use solstice_application::Command;
use solstice_application::features::find::FindCommand;
use solstice_domain::page::FindState;
use solstice_ui::prelude::{Key, Modifiers, Role};
use solstice_ui::testing::{button, role};

fn searching(query: &str, current: u32, total: u32) -> Screen {
    let (mut browser, tab) = reading();
    on_page(&mut browser, tab, |page| {
        page.find = Some(FindState {
            query: query.into(),
            current,
            total,
            ..FindState::default()
        });
    });
    screen(browser)
}

fn told(screen: &Screen) -> String {
    screen.find(role(Role::Status)).name
}

fn commands(found: impl IntoIterator<Item = FindCommand>) -> Vec<Command> {
    found.into_iter().map(Command::from).collect()
}

#[test]
fn what_is_typed_is_searched_at_once() {
    let mut screen = searching("", 0, 0);
    screen.type_text("t");
    assert_eq!(
        screen.messages(),
        commands([FindCommand::SetQuery("t".into())])
    );
}

#[test]
fn enter_goes_down_and_shift_enter_goes_up() {
    let mut screen = searching("tram", 3, 12);
    screen.press_key(Key::Enter);
    screen.press_key((Modifiers::SHIFT, Key::Enter));
    let expected = commands([FindCommand::Next, FindCommand::Previous]);
    assert_eq!(screen.messages(), expected);
}

#[test]
fn the_buttons_do_the_same_as_the_keys() {
    let mut screen = searching("tram", 3, 12);
    screen.click(button("Next match"));
    screen.click(button("Previous match"));
    screen.click(button("Close search"));
    let expected = commands([FindCommand::Next, FindCommand::Previous, FindCommand::Close]);
    assert_eq!(screen.messages(), expected);
}

#[test]
fn escape_closes_the_search() {
    let mut screen = searching("tram", 3, 12);
    screen.press_key(Key::Escape);
    assert_eq!(screen.messages(), commands([FindCommand::Close]));
}

#[test]
fn the_place_among_the_matches_is_told() {
    assert_eq!(told(&searching("tram", 3, 12)), "3 of 12");
    assert_eq!(told(&searching("", 0, 0)), "");
}

#[test]
fn a_search_without_a_match_says_so() {
    let screen = searching("zeppelin", 0, 0);
    assert_eq!(told(&screen), "Not found");
    assert!(screen.find(button("Next match")).disabled);
}

#[test]
fn the_page_keeps_the_pointer_beside_the_bar() {
    let screen = searching("tram", 3, 12);
    let bar = screen.bounds(role(Role::Search));
    let page = screen.frame().surfaces[0].rect;
    assert!(
        bar.x > page.x + page.width / 2.0,
        "in the corner of the page"
    );
    assert!(bar.y - page.y < 20.0);
}
