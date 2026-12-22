//! Panels that stay while the user has something to do with them.

use solstice_ui::PointerButton;
use solstice_ui::prelude::*;
use solstice_ui::testing::{Harness, key};

#[derive(Clone, Debug, PartialEq)]
enum Msg {
    Come,
    Go,
    Chosen,
}

struct Tab;

fn view(_: &()) -> Element<Msg> {
    let button = row().key("button").size(100.0, 30.0).focusable().popup(|| {
        column().child(
            row()
                .key("choice")
                .size(300.0, 40.0)
                .on_click(Msg::Chosen)
                .dismisses(),
        )
    });
    let tab = row().key("tab").size(100.0, 30.0).draggable(Tab);
    let panel = column()
        .key("panel")
        .size(100.0, 300.0)
        .on_linger(Msg::Come, Msg::Go)
        .on_drop(|_: Carried<'_, Tab>| Msg::Chosen)
        .child(button)
        .child(tab);
    row().align(Align::Start).child(panel)
}

fn screen() -> Harness<(), Msg> {
    let mut screen = Harness::new((), view).size(600.0, 400.0);
    screen.hover(key("panel"));
    assert_eq!(screen.take_messages(), [Msg::Come]);
    screen
}

#[test]
fn the_user_is_gone_when_the_pointer_leaves() {
    let mut screen = screen();
    screen.move_pointer(400.0, 200.0);
    assert_eq!(screen.take_messages(), [Msg::Go]);
}

#[test]
fn the_user_is_still_there_in_a_menu_that_sticks_out() {
    let mut screen = screen();
    screen.click(key("button"));
    screen.move_pointer(250.0, 50.0);
    screen.move_pointer(500.0, 300.0);
    assert_eq!(screen.take_messages(), [], "the menu is still open");
    screen.click(key("choice"));
    assert_eq!(screen.take_messages(), [Msg::Chosen, Msg::Go]);
}

#[test]
fn the_user_is_still_there_with_something_in_hand() {
    let mut screen = screen();
    screen.hover(key("tab"));
    screen.press_button(PointerButton::Primary);
    screen.move_pointer(60.0, 150.0);
    screen.move_pointer(60.0, 200.0);
    assert_eq!(screen.take_messages(), []);
    screen.move_pointer(400.0, 200.0);
    assert_eq!(screen.take_messages(), [Msg::Go]);
}

#[test]
fn the_user_is_there_as_long_as_the_keyboard_is() {
    let view = |(): &()| {
        let outside = row().key("outside").size(50.0, 30.0).on_click(Msg::Chosen);
        row().child(view(&())).child(outside)
    };
    let mut screen = Harness::new((), view).size(600.0, 400.0);
    screen.press_key(Key::Tab);
    assert_eq!(screen.take_messages(), [Msg::Come]);
    screen.move_pointer(300.0, 200.0);
    screen.move_pointer(500.0, 300.0);
    assert_eq!(screen.take_messages(), [], "the keyboard is still inside");
    screen.press_key(Key::Tab);
    assert!(screen.is_focused(key("outside")));
    assert_eq!(screen.take_messages(), [Msg::Go]);
}
