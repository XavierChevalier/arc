//! Text fields of several lines, input methods, and what is told about fields.

use crate::fields::{Msg, Screen, caret, line, screen, selected_width};
use crate::support::{RED, quads};
use solstice_ui::prelude::*;
use solstice_ui::testing::{Harness, key, role};

fn notes(value: &str) -> Screen {
    screen(value, |field| field.multiline().on_submit(Msg::Sent))
}

#[test]
fn enter_starts_a_line_and_control_enter_sends() {
    let mut screen = notes("one");
    let before = screen.bounds(key("field")).height;
    screen.press_key(Key::Enter);
    screen.type_text("two");
    assert_eq!(screen.state(), "one\ntwo");
    assert!((screen.bounds(key("field")).height - 2.0 * before).abs() < 1.0);
    screen.take_messages();
    screen.press_key((Modifiers::CONTROL, Key::Enter));
    assert_eq!(screen.messages(), [Msg::Sent("one\ntwo".into())]);
}

#[test]
fn arrows_go_from_line_to_line_and_remember_the_column() {
    let mut screen = notes("a long line\nb\na long line");
    let start = caret(&screen).unwrap();
    screen.press_key(Key::ArrowUp);
    assert!(caret(&screen).unwrap().x < start.x);
    screen.press_key(Key::ArrowUp);
    assert!((caret(&screen).unwrap().x - start.x).abs() < 0.6);
    screen.press_key(Key::ArrowUp);
    screen.type_text("^");
    assert!(
        screen.state().starts_with('^'),
        "beyond the first line, the start"
    );
    assert_eq!(screen.messages().len(), 1, "the arrows stay in the field");
}

#[test]
fn home_and_end_stay_on_the_line_on_screen() {
    let mut screen = notes("a paragraph long enough to be broken in several lines on screen");
    screen.press_key((Modifiers::CONTROL, Key::Home));
    screen.press_key(Key::ArrowDown);
    let line = caret(&screen).unwrap().y;
    assert!(line > 5.0);
    screen.press_key(Key::End);
    let end = caret(&screen).unwrap();
    assert!((end.y - line).abs() < 0.01 && end.x > 100.0);
    screen.press_key(Key::Home);
    let start = caret(&screen).unwrap();
    assert!((start.y - line).abs() < 0.01 && start.x < 1.0);
}

#[test]
fn a_long_note_scrolls_with_its_caret() {
    let mut screen = Harness::new(String::new(), |value: &String| {
        let field = text_field(value)
            .on_change(Msg::Changed)
            .multiline()
            .caret_color(RED);
        let field = field.element().key("field").autofocus().max_height(80.0);
        column().align(Align::Start).child(field.width(100.0))
    })
    .on_message(|value, message| {
        if let Msg::Changed(new) = message {
            *value = new;
        }
    });
    for _ in 0..12 {
        screen.type_text("a\n");
        let caret = quads(screen.scene())
            .into_iter()
            .find(|quad| quad.rect.width < 3.0);
        let caret = caret.unwrap().rect;
        assert!(caret.y >= 0.0 && caret.bottom() <= 80.5, "{caret:?}");
    }
    assert!((screen.bounds(key("field")).height - 80.0).abs() < 0.01);
}

#[test]
fn a_selection_covers_several_lines() {
    let mut screen = notes("one\ntwo\nthree");
    screen.press_key((Modifiers::CONTROL, 'a'.into()));
    assert!(selected_width(&screen) > 60.0);
    screen.press_key((Modifiers::CONTROL, 'c'.into()));
    assert_eq!(screen.clipboard(), "one\ntwo\nthree");
}

#[test]
fn a_word_is_composed_then_validated() {
    let mut screen = line("ab");
    screen.press_key(Key::ArrowLeft);
    let before = caret(&screen).unwrap();
    screen.compose("にほ");
    assert_eq!(screen.state(), "ab", "nothing is certain yet");
    let composing = caret(&screen).unwrap();
    assert!(composing.x > before.x + 10.0, "the caret is after it");
    let underline = |screen: &Screen| {
        let thin = |quad: &&solstice_ui::scene::Quad| quad.rect.height <= 1.0;
        quads(screen.scene())
            .into_iter()
            .find(thin)
            .map(|quad| quad.rect)
    };
    let line = underline(&screen).unwrap();
    assert!((line.x - before.x).abs() < 1.1 && (line.right() - composing.x).abs() < 1.1);

    screen.commit("日本");
    assert_eq!(screen.state(), "a日本b");
    assert_eq!(underline(&screen), None);
}

#[test]
fn composing_replaces_the_selection() {
    let mut screen = line("old");
    screen.press_key((Modifiers::CONTROL, 'a'.into()));
    screen.compose("ne");
    assert_eq!(screen.state(), "");
    screen.commit("new");
    assert_eq!(screen.state(), "new");
}

#[test]
fn an_abandoned_composition_leaves_no_trace() {
    let mut screen = line("ab");
    screen.compose("に");
    screen.compose("");
    assert_eq!(screen.state(), "ab");
    screen.type_text("c");
    assert_eq!(screen.state(), "abc");
}

#[test]
fn keys_are_for_the_input_method_while_it_composes() {
    let mut screen = line("ab");
    screen.compose("に");
    assert!(screen.press_key(Key::Backspace));
    assert_eq!(screen.state(), "ab");
}

#[test]
fn input_methods_know_where_the_caret_is() {
    let mut screen = line("ab");
    let area = screen.frame().text_input.unwrap();
    let caret = caret(&screen).unwrap();
    assert!((area.caret.x - caret.x).abs() < 1.0 && !area.password);
    screen.ui().clear_focus();
    screen.refresh();
    assert_eq!(screen.frame().text_input, None);

    let screen = crate::fields::screen("ab", |field| field.password(true));
    assert!(screen.frame().text_input.unwrap().password);
}

#[test]
fn a_field_reports_its_value() {
    let screen = notes("one");
    let field = screen.find(role(Role::MultilineTextInput));
    assert_eq!(
        (field.name.as_str(), field.value.as_deref()),
        ("Address", Some("one"))
    );
    assert_eq!(
        screen.dump().trim(),
        "MultilineTextInput \"Address\" value=\"one\" focused"
    );
}

#[test]
fn a_field_takes_a_reasonable_width_whatever_is_typed() {
    let wide = |value: &str| {
        let value = value.to_owned();
        let screen = Harness::<_, Msg>::of(move || {
            row()
                .child(text_field(value.clone()).element().key("field"))
                .child("Next")
        });
        screen.bounds(key("field")).width
    };
    let (short, long) = (wide(""), wide(&"long ".repeat(100)));
    assert!(
        (short - long).abs() < 0.01 && short > 100.0,
        "{short} {long}"
    );
}
