//! Typing, moving and selecting in a text field.

use crate::support::{BLUE, GREEN, RED, quad_filled, quads, runs};
use solstice_ui::prelude::*;
use solstice_ui::testing::{Harness, key, role};
use solstice_ui::{Input, Platform, TextField};

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Msg {
    Changed(String),
    Sent(String),
    Cancelled,
    Up,
    Letter,
}

pub(crate) type Screen = Harness<String, Msg>;

const CONTROL_SHIFT: Modifiers = Modifiers {
    shift: true,
    ..Modifiers::CONTROL
};

/// A screen whose only field is `build(text)`, focused with the caret at the end.
pub(crate) fn screen(value: &str, build: fn(TextField<Msg>) -> TextField<Msg>) -> Screen {
    let mut screen = Harness::new(value.to_owned(), move |value: &String| {
        let field = text_field(value).on_change(Msg::Changed).caret_color(RED);
        let field = build(field.selection_color(BLUE).hint_color(GREEN));
        let field = field.element().key("field").label("Address").width(200.0);
        column()
            .align(Align::Start)
            .child(field)
            .on_key(Key::ArrowUp, Msg::Up)
    })
    .on_message(|value, message| {
        if let Msg::Changed(new) = message {
            *value = new;
        }
    });
    screen.request_focus("field");
    screen
}

pub(crate) fn line(value: &str) -> Screen {
    screen(value, |field| field)
}

pub(crate) fn caret(screen: &Screen) -> Option<Rect> {
    quad_filled(screen.scene(), RED).map(|quad| quad.rect)
}

/// The width of everything selected.
pub(crate) fn selected_width(screen: &Screen) -> f32 {
    let selected = quads(screen.scene()).into_iter();
    let selected = selected.filter(|quad| quad.fill == solstice_ui::scene::Fill::Solid(BLUE));
    selected.map(|quad| quad.rect.width).sum()
}

#[test]
fn typing_inserts_at_the_caret() {
    let mut screen = line("ac");
    screen.press_key(Key::ArrowLeft);
    screen.type_text("b b");
    assert_eq!(screen.state(), "ab bc");
}

#[test]
fn several_keys_before_the_next_view_are_all_kept() {
    let mut screen = line("");
    let now = solstice_ui::Time::from_millis(1.0);
    let mut last = Vec::new();
    for letter in ['a', 'b', 'c'] {
        let input = solstice_ui::KeyInput::new(Key::from(letter));
        last = screen.ui().handle(Input::KeyDown(input), now).messages;
    }
    assert_eq!(last, [Msg::Changed("abc".into())]);
}

#[test]
fn the_view_has_the_last_word() {
    let mut screen = Harness::new(String::new(), |value: &String| {
        row().child(
            text_field(value)
                .on_change(Msg::Changed)
                .element()
                .autofocus(),
        )
    })
    .on_message(|value, message| {
        if let Msg::Changed(new) = message {
            *value = new.to_uppercase();
        }
    });
    screen.type_text("ab");
    assert_eq!(
        screen.find(role(Role::TextInput)).value.as_deref(),
        Some("AB")
    );
    screen.type_text("c");
    assert_eq!(screen.state(), "ABC", "the caret stayed at the end");
}

#[test]
fn letters_made_of_several_characters_go_as_one() {
    let mut screen = line("a👨‍👩‍👧e\u{301}");
    screen.press_key(Key::Backspace);
    assert_eq!(screen.state(), "a👨‍👩‍👧");
    screen.press_key(Key::ArrowLeft);
    screen.press_key(Key::Delete);
    assert_eq!(screen.state(), "a");
}

#[test]
fn words_are_crossed_and_erased_whole() {
    let mut screen = line("one two three");
    screen.press_key((Modifiers::CONTROL, Key::ArrowLeft));
    screen.press_key((Modifiers::CONTROL, Key::Backspace));
    assert_eq!(screen.state(), "one three");
    screen.press_key((Modifiers::CONTROL, Key::Delete));
    assert_eq!(screen.state(), "one ");
}

#[test]
fn a_mac_uses_option_and_command() {
    let mut screen = line("one two three");
    screen.ui().set_platform(Platform::MacOs);
    screen.press_key((Modifiers::ALT, Key::Backspace));
    assert_eq!(screen.state(), "one two ");
    screen.press_key((Modifiers::META, Key::ArrowLeft));
    screen.type_text("0 ");
    screen.press_key((Modifiers::CONTROL, 'e'.into()));
    screen.type_text("3");
    assert_eq!(screen.state(), "0 one two 3");
    screen.press_key((Modifiers::META, Key::Backspace));
    assert_eq!(screen.state(), "");
}

#[test]
fn shift_selects_and_typing_replaces() {
    let mut screen = line("one two");
    let extend = Modifiers {
        shift: true,
        ..Modifiers::CONTROL
    };
    screen.press_key((extend, Key::ArrowLeft));
    assert!(selected_width(&screen) > 5.0);
    assert_eq!(caret(&screen).map(|caret| caret.x > 20.0), Some(true));
    screen.type_text("2");
    assert_eq!(screen.state(), "one 2");
}

#[test]
fn leaving_a_selection_stops_at_its_edge() {
    let mut screen = line("one");
    screen.press_key((Modifiers::SHIFT, Key::Home));
    screen.press_key(Key::ArrowRight);
    screen.type_text("!");
    screen.press_key((Modifiers::CONTROL, 'a'.into()));
    screen.press_key(Key::ArrowLeft);
    screen.type_text("¡");
    assert_eq!(screen.state(), "¡one!");
}

#[test]
fn text_is_cut_copied_and_pasted() {
    let mut screen = line("one two");
    screen.press_key((Modifiers::CONTROL, 'a'.into()));
    screen.press_key((Modifiers::CONTROL, 'c'.into()));
    assert_eq!(screen.clipboard(), "one two");
    screen.press_key(Key::End);
    screen.press_key((CONTROL_SHIFT, Key::ArrowLeft));
    screen.press_key((Modifiers::CONTROL, 'x'.into()));
    assert_eq!(
        (screen.state().as_str(), screen.clipboard()),
        ("one ", "two")
    );
    screen.press_key((Modifiers::CONTROL, 'v'.into()));
    screen.press_key((Modifiers::CONTROL, 'v'.into()));
    assert_eq!(screen.state(), "one twotwo");
}

#[test]
fn nothing_selected_leaves_the_clipboard_alone() {
    let mut screen = line("one");
    screen.set_clipboard("kept");
    screen.press_key((Modifiers::CONTROL, 'c'.into()));
    screen.press_key((Modifiers::CONTROL, 'x'.into()));
    assert_eq!(
        (screen.clipboard(), screen.state().as_str()),
        ("kept", "one")
    );
}

#[test]
fn lines_pasted_in_a_single_line_are_joined() {
    let mut screen = line("");
    screen.set_clipboard("one\r\ntwo\n");
    screen.press_key((Modifiers::CONTROL, 'v'.into()));
    assert_eq!(screen.state(), "one two");
}

#[test]
fn changes_can_be_undone_and_done_again() {
    let mut screen = line("");
    screen.type_text("one two");
    screen.press_key((Modifiers::CONTROL, 'z'.into()));
    assert_eq!(screen.state(), "one ");
    screen.press_key((CONTROL_SHIFT, 'Z'.into()));
    assert_eq!(screen.state(), "one two");
}

#[test]
fn undo_does_not_go_before_the_first_text() {
    let mut screen = line("one");
    screen.press_key((Modifiers::CONTROL, 'z'.into()));
    assert_eq!(screen.state(), "one");
}

#[test]
fn enter_sends_and_escape_cancels() {
    let mut screen = screen("go", |field| {
        field.on_submit(Msg::Sent).on_cancel(Msg::Cancelled)
    });
    screen.press_key(Key::Enter);
    screen.press_key(Key::Escape);
    assert_eq!(screen.messages(), [Msg::Sent("go".into()), Msg::Cancelled]);
}

#[test]
fn arrows_a_single_line_does_not_use_go_to_the_list_around() {
    let mut screen = line("go");
    assert!(screen.press_key(Key::ArrowUp));
    assert_eq!(screen.messages(), [Msg::Up]);
    assert!(!screen.press_key(Key::ArrowDown));
}

#[test]
fn a_letter_goes_to_the_field_before_the_shortcuts_around() {
    let mut screen = Harness::new(String::new(), |value: &String| {
        let field = text_field(value)
            .on_change(Msg::Changed)
            .element()
            .autofocus();
        row().child(field).on_key('a', Msg::Letter)
    });
    screen.press_key('a');
    assert_eq!(screen.messages(), [Msg::Changed("a".into())]);
}

#[test]
fn a_placeholder_shows_while_there_is_nothing() {
    let mut screen = screen("", |field| field.placeholder("Search or type an address"));
    assert_eq!(runs(screen.scene())[0].color, GREEN);
    screen.type_text("a");
    assert!(runs(screen.scene()).iter().all(|run| run.color != GREEN));
}

#[test]
fn the_likely_end_can_be_accepted() {
    for key in [Key::ArrowRight, Key::Tab, Key::End] {
        let mut screen = screen("", |field| field.completion("stice"));
        screen.type_text("sol");
        assert!(runs(screen.scene()).iter().any(|run| run.color == GREEN));
        screen.press_key(key);
        assert_eq!(screen.state(), "solstice");
    }
}

#[test]
fn the_likely_end_hides_when_it_would_be_in_the_way() {
    let shown = |screen: &Screen| runs(screen.scene()).iter().any(|run| run.color == GREEN);
    let mut screen = screen("solar", |field| field.completion("-powered"));
    assert!(shown(&screen));
    screen.press_key(Key::Backspace);
    assert!(!shown(&screen), "after an erasure");
    screen.type_text("r");
    assert!(shown(&screen));
    screen.press_key(Key::ArrowLeft);
    assert!(!shown(&screen), "inside the text");
}

#[test]
fn a_password_is_neither_shown_nor_copied() {
    let mut screen = screen("one two", |field| field.password(true));
    let glyphs = runs(screen.scene())[0].glyphs.clone();
    assert_eq!(glyphs.len(), 7);
    assert!(
        glyphs
            .iter()
            .all(|glyph| glyph.key.glyph_id == glyphs[0].key.glyph_id)
    );
    screen.press_key((Modifiers::CONTROL, 'a'.into()));
    screen.press_key((Modifiers::CONTROL, 'c'.into()));
    assert_eq!(screen.clipboard(), "");
    let found = screen.find(role(Role::PasswordInput));
    assert_eq!(found.value.as_deref(), Some("•••••••"));
    assert!(!format!("{:?}", screen.ui()).contains("two"));
    screen.press_key(Key::End);
    screen.press_key((Modifiers::CONTROL, Key::Backspace));
    assert_eq!(screen.state(), "", "words are not told apart");
}

#[test]
fn a_field_without_change_can_only_be_read() {
    let mut screen = Harness::<_, Msg>::new(String::from("fixed"), |value: &String| {
        row().child(text_field(value).element().autofocus())
    });
    assert!(!screen.press_key('a'));
    screen.press_key((Modifiers::CONTROL, 'a'.into()));
    screen.press_key((Modifiers::CONTROL, 'c'.into()));
    assert_eq!(screen.clipboard(), "fixed");
}

#[test]
fn the_field_can_be_selected_when_it_gets_the_focus() {
    let mut screen = screen("old", TextField::select_all_on_focus);
    screen.type_text("new");
    assert_eq!(screen.state(), "new");
}

#[test]
fn a_first_click_selects_everything_and_a_second_places_the_caret() {
    let mut screen = screen("old", TextField::select_all_on_focus);
    screen.ui().clear_focus();
    screen.refresh();
    assert_eq!(caret(&screen), None);
    screen.click_at(12.0, 8.0);
    assert!(selected_width(&screen) > 15.0);
    screen.advance(1000.0);
    screen.click_at(1.0, 8.0);
    assert!(selected_width(&screen).abs() < 0.01);
    screen.type_text(">");
    assert_eq!(screen.state(), ">old");
}

#[test]
fn a_disabled_field_ignores_everything() {
    let mut screen = Harness::new(String::from("a"), |value: &String| {
        let field = text_field(value).on_change(Msg::Changed).element();
        column().child(field.key("field").disabled(true))
    });
    screen.click(key("field"));
    screen.type_text("b");
    assert_eq!(screen.messages(), []);
    assert!(screen.focused().is_none());
}
