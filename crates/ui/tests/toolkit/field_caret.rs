//! The caret and the selection of a single line, with the pointer and through time.

use crate::fields::{Screen, caret, line};
use crate::support::runs;
use solstice_ui::prelude::*;
use solstice_ui::{Input, PointerButton, Wake};

#[test]
fn the_pointer_places_the_caret_and_selects() {
    let mut screen = line("one two three");
    screen.click_at(0.5, 8.0);
    screen.type_text("!");
    assert_eq!(screen.state(), "!one two three");

    screen.advance(1000.0);
    screen.move_pointer(1.0, 8.0);
    screen.press_button(PointerButton::Primary);
    screen.move_pointer(500.0, 300.0);
    screen.release_button(PointerButton::Primary);
    screen.press_key(Key::Backspace);
    assert_eq!(screen.state(), "");
}

#[test]
fn a_double_click_selects_a_word_and_a_triple_click_everything() {
    let mut screen = line("one two three");
    let middle = {
        screen.press_key(Key::Home);
        screen.press_key((Modifiers::CONTROL, Key::ArrowRight));
        screen.press_key((Modifiers::CONTROL, Key::ArrowRight));
        caret(&screen).unwrap().x - 5.0
    };
    screen.click_at(middle, 8.0);
    screen.click_at(middle, 8.0);
    screen.press_key((Modifiers::CONTROL, 'c'.into()));
    assert_eq!(screen.clipboard(), "two");
    screen.click_at(middle, 8.0);
    screen.press_key((Modifiers::CONTROL, 'c'.into()));
    assert_eq!(screen.clipboard(), "one two three");
}

#[test]
fn the_text_scrolls_to_keep_the_caret_visible() {
    let long = "a rather long sentence that cannot fit in such a narrow field";
    let mut screen = line(long);
    let inside = |screen: &Screen| {
        let caret = caret(screen).unwrap();
        caret.x >= 0.0 && caret.right() <= 200.0
    };
    assert!(inside(&screen));
    let first = |screen: &Screen| runs(screen.scene())[0].glyphs[0].x;
    assert!(first(&screen) < -50);
    screen.press_key(Key::Home);
    assert!(inside(&screen) && first(&screen) >= 0);
    for _ in 0..long.len() {
        screen.press_key(Key::ArrowRight);
        assert!(inside(&screen));
    }
    screen.ui().clear_focus();
    screen.refresh();
    assert!(first(&screen) >= 0, "read from the start again");
}

#[test]
fn the_caret_blinks_then_rests() {
    let mut screen = line("a");
    assert!(caret(&screen).is_some());
    screen.advance(600.0);
    assert!(caret(&screen).is_none());
    screen.type_text("b");
    assert!(caret(&screen).is_some(), "typing shows it at once");
    screen.settle();
    assert!(caret(&screen).is_some());
    assert_eq!(screen.frame().wake, Wake::Idle);
}

#[test]
fn a_field_in_another_window_has_no_caret() {
    let mut screen = line("a");
    screen.input(Input::WindowFocused(false));
    assert_eq!(caret(&screen), None);
    assert!(screen.is_idle());
    screen.input(Input::WindowFocused(true));
    assert!(caret(&screen).is_some());
}
