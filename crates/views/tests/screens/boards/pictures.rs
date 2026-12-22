//! Boards compared with reference pictures.

use super::{FLOWERS, GARDEN, PLAN, blank, drag, drawing, garden, on, place};
use crate::library::{at_night, card, in_french};
use crate::support::{crop, draw, screen};
use solstice_application::features::boards::{CanvasCommand, Tool};
use solstice_application::features::splits::SplitCommand;
use solstice_domain::canvas::Board;
use solstice_domain::theme::brand;
use solstice_domain::workspace::SplitSide;
use solstice_testkit::browser::Browser;
use solstice_testkit::golden::assert_golden;
use solstice_ui::testing::{Query, button};
use solstice_ui::{Fonts, PointerButton};

fn choose(browser: &mut Browser, shape: u64) {
    browser.arrange(|state| {
        if let Some(session) = state.boards.get_mut(GARDEN) {
            session.selection = [shape].into();
        }
    });
}

/// The same garden, drawn on dark paper.
fn at_dusk() -> Board {
    let mut board = garden();
    board.background = brand::INK;
    // What is written in light shapes stays dark.
    for shape in board.shapes.iter_mut().filter(|shape| shape.id >= 5) {
        if shape.color == brand::INK {
            shape.color = brand::FROST;
        }
    }
    board
}

#[test]
fn a_board_with_a_chosen_shape() {
    let mut browser = drawing(garden());
    choose(&mut browser, FLOWERS);
    assert_golden("screens/boards-chosen", &card(browser, 1.0));
}

#[test]
fn a_board_at_night_in_french() {
    let mut browser = drawing(at_dusk());
    in_french(&mut browser);
    at_night(&mut browser);
    browser.send(on(CanvasCommand::SetTool(Tool::Pen)));
    assert_golden("screens/boards-night", &card(browser, 1.0));
}

#[test]
fn a_text_being_typed() {
    let mut browser = drawing(garden());
    browser.send(on(CanvasCommand::EditText(PLAN)));
    assert_golden("screens/boards-writing", &card(browser, 1.0));
}

#[test]
fn a_blank_board() {
    assert_golden("screens/boards-blank", &card(drawing(blank()), 1.0));
}

#[test]
fn a_board_in_half_a_window() {
    let mut browser = drawing(garden());
    let board = browser.active_tab();
    let page = browser.open("https://example.com/");
    if let Some(target) = board {
        let side = SplitSide::Right;
        let tab = page;
        browser.send(SplitCommand::With {
            target: target.into(),
            tab,
            side,
        });
        browser.activate(target);
    }
    choose(&mut browser, FLOWERS);
    assert_golden("screens/boards-narrow", &card(browser, 1.0));
}

/// After some clicks, which open popups.
fn after(browser: Browser, clicks: &[Query]) -> image::RgbaImage {
    let fonts = Fonts::embedded();
    let area = browser.state().layout(browser.window()).card;
    let mut screen = screen(browser);
    for query in clicks {
        screen.click(query.clone());
        screen.settle();
    }
    crop(&draw(&screen, &fonts, &[], 1.0), area, 1.0)
}

#[test]
fn the_fills_of_a_shape() {
    let mut browser = drawing(garden());
    choose(&mut browser, FLOWERS);
    assert_golden("screens/boards-fills", &after(browser, &[button("Fill")]));
}

#[test]
fn the_papers_of_a_board() {
    let more = button("Paper and more");
    assert_golden(
        "screens/boards-papers",
        &after(drawing(garden()), &[more]),
    );
}

#[test]
fn a_shape_aligned_while_it_moves() {
    let browser = drawing(garden());
    let area = browser.state().layout(browser.window()).card;
    let fonts = Fonts::embedded();
    let mut screen = screen(browser);
    drag(&mut screen, (30.0, 30.0), (31.0, 31.0));
    let from = place(screen.state(), 200.0, 100.0);
    screen.move_pointer(from.0, from.1);
    screen.press_button(PointerButton::Primary);
    screen.move_pointer(from.0 + 3.0, from.1 + 30.0);
    screen.settle();
    let picture = crop(&draw(&screen, &fonts, &[], 1.0), area, 1.0);
    assert_golden("screens/boards-aligned", &picture);
}
