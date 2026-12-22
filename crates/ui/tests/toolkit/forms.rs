//! Fields whose text stays in the toolkit until the whole form is sent.

use solstice_ui::prelude::*;
use solstice_ui::testing::{Harness, button, key, role};

#[derive(Clone, Debug, PartialEq)]
enum Msg {
    SignIn(String, String),
    Cancelled,
}

fn form(_: &u8) -> Element<Msg> {
    let field = |name: &'static str, start: &'static str, masked: bool| {
        let field = text_field(start).kept(name).password(masked).element();
        field.key(name).label(name).width(200.0)
    };
    column()
        .key("form")
        .on_send(|entries| {
            Msg::SignIn(
                entries.text("user").to_owned(),
                entries.text("secret").to_owned(),
            )
        })
        .child(field("user", "ada", false))
        .child(field("secret", "", true))
        .child(
            row()
                .size(80.0, 30.0)
                .label("Cancel")
                .on_click(Msg::Cancelled),
        )
        .child(
            row()
                .size(80.0, 30.0)
                .role(Role::Button)
                .label("Sign in")
                .sends(),
        )
}

fn screen() -> Harness<u8, Msg> {
    Harness::new(0, form)
}

#[test]
fn a_button_sends_what_was_typed_in_every_field() {
    let mut screen = screen();
    screen.click(key("user"));
    screen.press_key(Key::End);
    screen.type_text(" lovelace");
    screen.click(key("secret"));
    screen.type_text("engine");
    assert_eq!(screen.messages(), [], "nothing is told while typing");
    screen.click(button("Sign in"));
    let sent = Msg::SignIn("ada lovelace".into(), "engine".into());
    assert_eq!(screen.messages(), [sent]);
}

#[test]
fn enter_in_a_field_sends_the_form() {
    let mut screen = screen();
    screen.click(key("secret"));
    screen.type_text("engine");
    screen.press_key(Key::Enter);
    let sent = Msg::SignIn("ada".into(), "engine".into());
    assert_eq!(screen.messages(), [sent]);
}

#[test]
fn the_keyboard_can_press_the_button_that_sends() {
    let mut screen = screen();
    screen.request_focus("secret");
    screen.press_key(Key::Tab);
    screen.press_key(Key::Tab);
    screen.press_key(Key::Space);
    assert_eq!(
        screen.messages(),
        [Msg::SignIn("ada".into(), String::new())]
    );
}

#[test]
fn other_buttons_of_the_form_keep_their_own_message() {
    let mut screen = screen();
    screen.click(button("Cancel"));
    assert_eq!(screen.messages(), [Msg::Cancelled]);
}

#[test]
fn what_is_typed_survives_the_next_views() {
    let mut screen = screen();
    screen.click(key("user"));
    screen.press_key(Key::End);
    screen.type_text("!");
    screen.set(|tick| *tick += 1);
    screen.settle();
    let shown = screen.find(role(Role::TextInput)).value;
    assert_eq!(shown.as_deref(), Some("ada!"));
}

#[test]
fn the_entries_never_show_their_texts_in_a_log() {
    let mut screen = Harness::new(0, |_: &u8| {
        let field = text_field("hunter2").kept("secret").element();
        column()
            .on_send(|entries| format!("{entries:?}"))
            .child(field.key("secret").width(100.0))
    });
    screen.click(key("secret"));
    screen.press_key(Key::Enter);
    let log: &String = &screen.messages()[0];
    assert!(log.contains("secret") && !log.contains("hunter2"), "{log}");
}
