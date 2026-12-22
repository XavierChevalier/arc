//! The boards of the library.

use super::{GARDEN, garden};
use crate::library::{at_night, card, in_french, visit};
use crate::support::{Screen, screen};
use solstice_application::Documents;
use solstice_application::features::boards::BoardCommand;
use solstice_application::internal_page::InternalPage;
use solstice_application::state::{Overlay, Question};
use solstice_domain::canvas::Board;
use solstice_domain::ids::BoardId;
use solstice_domain::theme::brand;
use solstice_domain::time::{DAY, HOUR};
use solstice_testkit::browser::{Browser, START};
use solstice_testkit::golden::assert_golden;
use solstice_ui::testing::{button, key, label, role};
use solstice_ui::{Key, Role};

const HOUSE: BoardId = BoardId(51);
const LONG_NAME: &str = "A plan for the house by the sea, with every room and its colours";

/// Two boards, the garden changed last.
fn shelf() -> Browser {
    let mut house = Board {
        id: HOUSE,
        name: LONG_NAME.into(),
        background: brand::INK,
        updated_at: START.plus(-DAY - HOUR),
        ..garden()
    };
    house.shapes.truncate(1);
    library(vec![house, garden()])
}

fn library(boards: Vec<Board>) -> Browser {
    let mut browser = Browser::with_documents(Documents {
        boards,
        ..Documents::default()
    });
    visit(&mut browser, "solstice://library/boards");
    browser
}

fn shown(screen: &Screen) -> Option<InternalPage> {
    let browser = screen.state();
    let tab = browser.state().active_tab(browser.window())?;
    browser.state().internal_page(tab)
}

#[test]
fn a_board_opens_from_its_picture() {
    let mut screen = screen(shelf());
    screen.click(button("Garden"));
    assert_eq!(shown(&screen), Some(InternalPage::Board(GARDEN)));
}

#[test]
fn a_board_opens_from_the_keyboard() {
    let mut screen = screen(shelf());
    screen.press_key(Key::Tab);
    while !screen.is_focused(button("Garden")) {
        assert!(screen.focused().is_some(), "out of reach");
        screen.press_key(Key::Tab);
    }
    screen.press_key(Key::Enter);
    assert_eq!(shown(&screen), Some(InternalPage::Board(GARDEN)));
}

#[test]
fn the_board_changed_last_comes_first() {
    let screen = screen(shelf());
    let garden = screen.bounds(button("Garden"));
    let house = screen.bounds(button(LONG_NAME));
    assert!(garden.x < house.x, "{garden:?} {house:?}");
}

#[test]
fn a_new_board_is_made_from_the_library() {
    let mut screen = screen(library(Vec::new()));
    assert!(screen.exists(label("No boards yet")));
    screen.click(key("create"));
    assert!(matches!(shown(&screen), Some(InternalPage::Board(_))));
}

#[test]
fn a_board_is_duplicated_from_its_menu() {
    let mut screen = screen(shelf());
    screen.click(button("More about Garden"));
    screen.click(role(Role::MenuItem).named("Duplicate the board"));
    let duplicate = BoardCommand::Duplicate(GARDEN);
    assert!(screen.messages().contains(&duplicate.into()));
    assert_eq!(screen.state().state().boards.iter().count(), 3);
}

#[test]
fn a_board_is_not_deleted_without_a_question() {
    let mut screen = screen(shelf());
    screen.click(button("More about Garden"));
    screen.click(role(Role::MenuItem).named("Delete the board"));
    let overlay = &screen.state().window().overlay;
    let name = String::from("Garden");
    assert!(matches!(
        overlay,
        Some(Overlay::Confirm(asked)) if asked.question == Question::DeleteBoard { name }
    ));
}

#[test]
fn boards_side_by_side() {
    assert_golden("screens/boards-library", &card(shelf(), 1.0));
}

#[test]
fn boards_side_by_side_at_night_in_french() {
    let mut browser = shelf();
    in_french(&mut browser);
    at_night(&mut browser);
    assert_golden("screens/boards-library-night", &card(browser, 1.0));
}

#[test]
fn a_library_without_boards() {
    let picture = card(library(Vec::new()), 1.0);
    assert_golden("screens/boards-library-empty", &picture);
}
