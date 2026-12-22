//! Texts: typed where they stay.

use super::{GARDEN, PLAN, blank, click, drawing, garden_on_screen, place, session};
use crate::support::{Screen, screen};
use solstice_application::features::boards::Tool;
use solstice_domain::canvas::ShapeKind;
use solstice_ui::testing::{Query, role};
use solstice_ui::{Key, Modifiers, PointerButton, Role};

fn field() -> Query {
    role(Role::MultilineTextInput).named("Text on the board")
}

fn texts(screen: &Screen) -> Vec<String> {
    let shapes = session(screen.state()).board().shapes.iter();
    let text = shapes.filter_map(|shape| match &shape.kind {
        ShapeKind::Text { text, .. } => Some(text.clone()),
        _ => None,
    });
    text.collect()
}

fn double_click(screen: &mut Screen, x: f32, y: f32) {
    let (x, y) = place(screen.state(), x, y);
    screen.move_pointer(x, y);
    for _ in 0..2 {
        screen.press_button(PointerButton::Primary);
        screen.release_button(PointerButton::Primary);
    }
}

#[test]
fn a_double_click_on_the_sheet_starts_a_text() {
    let mut screen = screen(drawing(blank()));
    double_click(&mut screen, 200.0, 200.0);
    screen.type_text("Water the plants");
    assert_eq!(texts(&screen), ["Water the plants"]);
}

#[test]
fn letters_typed_in_a_text_are_not_shortcuts() {
    let mut screen = screen(drawing(blank()));
    screen.press_key('t');
    click(&mut screen, 200.0, 200.0);
    screen.type_text("her pet");
    assert_eq!(texts(&screen), ["her pet"]);
    assert_eq!(session(screen.state()).tool, Tool::Select);
}

#[test]
fn a_finished_text_gives_the_keyboard_back_to_the_board() {
    let mut screen = screen(drawing(blank()));
    double_click(&mut screen, 200.0, 200.0);
    screen.type_text("Water");
    screen.press_key(Key::Escape);
    assert!(!screen.exists(field()));
    screen.press_key('r');
    assert_eq!(session(screen.state()).tool, Tool::Rectangle);
}

#[test]
fn a_press_elsewhere_finishes_the_text() {
    let mut screen = screen(drawing(blank()));
    double_click(&mut screen, 200.0, 200.0);
    screen.type_text("Water");
    click(&mut screen, 400.0, 400.0);
    assert!(!screen.exists(field()));
    assert_eq!(texts(&screen), ["Water"]);
    screen.press_key('p');
    assert_eq!(session(screen.state()).tool, Tool::Pen);
}

#[test]
fn enter_goes_into_the_chosen_text() {
    let mut screen = garden_on_screen();
    click(&mut screen, 385.0, 300.0);
    screen.press_key(Key::Enter);
    screen.press_key((Modifiers::CONTROL, Key::End));
    screen.type_text(" jump");
    let text = texts(&screen).pop().unwrap();
    assert!(text.ends_with("to watch them jump"), "{text}");
    assert_eq!(
        session(screen.state()).selection.first(),
        Some(&PLAN),
        "the text is still chosen"
    );
}

#[test]
fn a_text_being_typed_has_room_for_its_letters() {
    let mut screen = screen(drawing(blank()));
    double_click(&mut screen, 100.0, 200.0);
    screen.type_text("w");
    let narrow = screen.bounds(field()).width;
    screen.type_text("ater the plants every morning");
    assert!(screen.bounds(field()).width > narrow + 200.0);
}

#[test]
fn a_board_is_renamed_where_its_name_is() {
    let mut screen = garden_on_screen();
    let name = role(Role::TextInput).named("Name of the board");
    screen.click(name.clone());
    screen.press_key((Modifiers::CONTROL, 'a'.into()));
    screen.type_text("Orchard");
    screen.press_key(Key::Enter);
    let board = screen.state().state().boards.get(GARDEN).unwrap().board();
    assert_eq!(board.name, "Orchard");
}
