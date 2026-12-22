use solstice_ui::prelude::*;
use solstice_ui::testing::{Harness, button};

#[derive(Clone, Copy, Debug, PartialEq)]
enum Msg {
    Go,
    Down,
    RowDown,
    Save,
    Close(&'static str),
}

fn field(name: &'static str) -> Element<Msg> {
    row().label(name).height(20.0).focusable()
}

#[test]
fn enter_and_space_click_the_focused_button() {
    let mut screen = Harness::of(|| column().child(row().label("Go").on_click(Msg::Go)));
    screen.press_key(Key::Enter);
    assert_eq!(screen.messages(), [], "nothing has the focus");
    screen.press_key(Key::Tab);
    screen.press_key(Key::Enter);
    screen.press_key(Key::Space);
    assert_eq!(screen.messages(), [Msg::Go, Msg::Go]);
}

#[test]
fn keys_go_from_the_focus_outwards() {
    let mut screen = Harness::of(|| {
        column()
            .on_key(Key::ArrowDown, Msg::Down)
            .child(field("Plain").autofocus())
            .child(field("Special").on_key(Key::ArrowDown, Msg::RowDown))
    });
    screen.press_key(Key::ArrowDown);
    screen.press_key(Key::Tab);
    screen.press_key(Key::ArrowDown);
    assert_eq!(screen.messages(), [Msg::Down, Msg::RowDown]);
}

#[test]
fn a_chord_needs_its_modifiers_and_only_them() {
    let save = (Modifiers::CONTROL, Key::from('s'));
    let mut screen = Harness::of(move || column().on_key(save.clone(), Msg::Save));
    screen.press_key(Key::from('s'));
    assert_eq!(screen.messages(), []);
    assert!(screen.press_key((Modifiers::CONTROL, Key::from('s'))));
    assert_eq!(screen.messages(), [Msg::Save]);
}

#[test]
fn escape_closes_what_holds_the_focus_first() {
    let mut screen = Harness::of(|| {
        column()
            .on_escape(Msg::Close("window"))
            .child(
                column()
                    .on_escape(Msg::Close("panel"))
                    .child(field("Inside")),
            )
            .child(field("Outside"))
    });
    screen.click("Inside");
    screen.press_key(Key::Escape);
    screen.click("Outside");
    screen.press_key(Key::Escape);
    assert_eq!(
        screen.messages(),
        [Msg::Close("panel"), Msg::Close("window")]
    );
}

#[test]
fn escape_reaches_the_topmost_menu_when_nothing_closer_listens() {
    let menu = |name: &'static str, layer: i16| {
        row().square(10.0).layer(layer).on_escape(Msg::Close(name))
    };
    let mut screen = Harness::of(move || {
        column()
            .child(field("Field").autofocus())
            .child(menu("top", 5))
            .child(menu("bottom", 1))
    });
    screen.press_key(Key::Escape);
    assert_eq!(screen.messages(), [Msg::Close("top")]);
}

#[test]
fn a_key_nobody_wants_is_left_to_the_shell() {
    let mut screen = Harness::of(|| column().child(row().label("Go").on_click(Msg::Go)));
    assert!(!screen.press_key(Key::Function(5)));
    assert!(screen.press_key(Key::Tab));
    assert!(screen.is_focused(button("Go")));
}

#[test]
fn a_disabled_button_does_not_answer_the_keyboard() {
    let mut screen = Harness::new(false, |off: &bool| {
        column().child(row().label("Go").on_click(Msg::Go).disabled(*off))
    });
    screen.press_key(Key::Tab);
    screen.set(|off| *off = true);
    screen.press_key(Key::Enter);
    assert_eq!(screen.messages(), []);
}
