//! Names changed where they are shown.

use solstice_ui::Key;
use solstice_ui::prelude::*;
use solstice_ui::testing::{Harness, key};

#[derive(Clone, Debug, PartialEq)]
enum Msg {
    Name(String),
    Cancel,
    Next,
}

fn view(editing: &bool) -> Element<Msg> {
    let field = text_field("Garden")
        .in_place()
        .select_all_on_focus()
        .on_submit(Msg::Name)
        .on_cancel(Msg::Cancel)
        .element()
        .key("field")
        .label("Name")
        .size(200.0, 30.0)
        .autofocus();
    column()
        .child(row().key("next").size(200.0, 30.0).on_click(Msg::Next))
        .children(editing.then_some(field))
}

fn screen() -> Harness<bool, Msg> {
    let mut screen = Harness::new(false, view).on_message(|editing, message| {
        *editing = matches!(message, Msg::Next);
    });
    screen.set(|editing| *editing = true);
    screen
}

#[test]
fn enter_submits_what_was_typed_over_the_old_name() {
    let mut screen = screen();
    screen.type_text("Orchard");
    screen.press_key(Key::Enter);
    assert_eq!(screen.take_messages(), [Msg::Name("Orchard".into())]);
}

#[test]
fn what_is_typed_stays_when_the_view_is_drawn_again() {
    let mut screen = screen();
    screen.type_text("Or");
    screen.advance(1_000.0);
    screen.type_text("chard");
    screen.press_key(Key::Enter);
    assert_eq!(screen.take_messages(), [Msg::Name("Orchard".into())]);
}

#[test]
fn going_elsewhere_submits_too_and_only_once() {
    let mut screen = screen();
    screen.type_text("Orchard");
    screen.click(key("next"));
    let expected = [Msg::Name("Orchard".into()), Msg::Next];
    assert_eq!(screen.take_messages(), expected);
}

#[test]
fn escape_gives_up() {
    let mut screen = screen();
    screen.type_text("Orchard");
    screen.press_key(Key::Escape);
    assert_eq!(screen.take_messages(), [Msg::Cancel]);
}

/// Rows that arrows go through, one of which is renamed, above a page.
#[expect(
    clippy::ref_option,
    reason = "a view borrows the whole state of its screen"
)]
fn rows_and_page(renamed: &Option<usize>) -> Element<Msg> {
    let rows = ["Oak", "Elm"].into_iter().enumerate().map(|(at, name)| {
        if *renamed == Some(at) {
            let field = text_field(name)
                .in_place()
                .on_submit(Msg::Name)
                .on_cancel(Msg::Cancel);
            field.element().key("field").size(200.0, 30.0).autofocus()
        } else {
            let row = row().key(name).size(200.0, 30.0).focusable();
            row.on_click(Msg::Next)
        }
    });
    let list = column().arrow_keys(ArrowKeys::VERTICAL).children(rows);
    column()
        .child(list)
        .child(page_surface(7).key("page").size(200.0, 100.0))
}

#[test]
fn whoever_had_the_keyboard_has_it_back_once_the_name_is_typed() {
    for (last, message) in [
        (Key::Enter, Msg::Name("Oak".into())),
        (Key::Escape, Msg::Cancel),
    ] {
        let mut screen = Harness::new(None, rows_and_page).on_message(|renamed, _| *renamed = None);
        screen.click(key("page"));
        screen.set(|renamed| *renamed = Some(0));
        assert!(screen.is_focused(key("field")));
        screen.press_key(last.clone());
        assert_eq!(screen.take_messages(), [message]);
        assert!(screen.is_focused(key("page")), "after {last:?}");
    }
}
