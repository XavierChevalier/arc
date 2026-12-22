//! Menus opened from another menu, and those of the secondary button.

use crate::popups::{choice, is_open, menu, screen};
use solstice_ui::PointerButton;
use solstice_ui::prelude::*;
use solstice_ui::testing::{Harness, button, role};

#[test]
fn a_submenu_opens_beside_its_item_when_the_pointer_rests_there() {
    let mut screen = screen();
    screen.click(button("File"));
    screen.hover("Export");
    assert!(!screen.exists("As text"));
    screen.advance(300.0);
    let (export, image) = (screen.bounds("Export"), screen.bounds("As image"));
    assert!(image.x >= export.right() && (image.y - export.y).abs() < 1.0);

    // Crossing another item on the way does not close it.
    screen.hover("Share");
    screen.advance(50.0);
    screen.hover("As text");
    screen.advance(300.0);
    screen.click("As text");
    assert_eq!(screen.messages(), ["As text"]);
    assert!(!is_open(&screen));
}

#[test]
fn resting_on_another_item_closes_the_submenu() {
    let mut screen = screen();
    screen.click(button("File"));
    screen.click("Export");
    assert!(screen.exists("As text"));
    screen.hover("Open");
    screen.advance(300.0);
    assert!(!screen.exists("As text") && is_open(&screen));
}

#[test]
fn a_context_menu_opens_at_the_pointer() {
    let mut screen = screen();
    screen.move_pointer(60.0, 230.0);
    screen.press_button(PointerButton::Secondary);
    screen.release_button(PointerButton::Secondary);
    let menu = screen.bounds(role(Role::Menu));
    assert!(
        (menu.x - 60.0).abs() < 0.01 && (menu.y - 232.0).abs() < 0.01,
        "{menu:?}"
    );
    screen.click("Mute");
    assert_eq!(screen.messages(), ["Mute"]);
}

#[test]
fn the_keyboard_can_ask_for_a_context_menu() {
    let mut screen = screen();
    for _ in 0..3 {
        screen.press_key(Key::Tab);
    }
    let by_function = solstice_ui::input::Chord::from((Modifiers::SHIFT, Key::Function(10)));
    for keys in [by_function, Key::ContextMenu.into()] {
        assert!(screen.press_key(keys));
        assert!(screen.is_focused("Pin"));
        screen.press_key(Key::Escape);
        assert!(!screen.exists("Pin"));
    }
}

#[test]
fn escape_closes_one_level_at_a_time() {
    let mut screen = screen();
    screen.press_key(Key::Tab);
    screen.press_key(Key::ArrowDown);
    screen.type_text("e");
    screen.press_key(Key::ArrowRight);
    assert!(screen.is_focused("As image"));
    screen.press_key(Key::Escape);
    assert!(screen.is_focused("Export"));
    screen.press_key(Key::ArrowRight);
    screen.press_key(Key::ArrowLeft);
    assert!(screen.is_focused("Export"));
    screen.press_key(Key::Escape);
    assert!(!is_open(&screen));
}

#[test]
fn the_keys_of_a_row_do_not_work_in_its_menu() {
    let mut screen = Harness::of(|| {
        let menu = || menu([choice("Pin"), choice("Mute")]);
        let tab = row()
            .key("tab")
            .size(100.0, 20.0)
            .on_click("open")
            .on_key(Key::Delete, "close");
        column()
            .child(tab.context_menu(menu))
            .on_key((Modifiers::CONTROL, Key::from('w')), "quit")
    });
    screen.press_key(Key::Tab);
    screen.press_key((Modifiers::SHIFT, Key::Function(10)));
    screen.press_key(Key::Delete);
    screen.press_key((Modifiers::CONTROL, Key::from('w')));
    assert_eq!(screen.messages(), ["quit"]);
}
