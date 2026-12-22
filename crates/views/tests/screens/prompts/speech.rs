//! What pages say must never pass for the words of the browser.

use super::{REQUEST, answers, asked, title};
use crate::support::Screen;
use solstice_application::features::prompts::{Answer, PageQuestion};
use solstice_application::ports::engine::DialogKind;
use solstice_testkit::browser::WINDOW;
use solstice_ui::prelude::{Key, Role};
use solstice_ui::testing::{button, role};

fn says(kind: DialogKind, origin: &str, message: &str) -> PageQuestion {
    PageQuestion::Dialog {
        request: REQUEST,
        kind,
        origin: origin.into(),
        message: message.into(),
        default_text: String::new(),
    }
}

fn is_in_sight(screen: &Screen, name: &str) -> bool {
    let button = screen.bounds(button(name));
    button.y > 0.0 && button.y + button.height < WINDOW.height
}

#[test]
fn the_site_that_speaks_is_always_named() {
    for (origin, expected) in [
        ("https://example.com", "example.com says"),
        ("https://www.solstice.example:8080", "solstice.example says"),
        ("null", "This page says"),
        ("", "This page says"),
    ] {
        let (screen, _) = asked(says(DialogKind::Alert, origin, "Hello"));
        assert_eq!(title(&screen), expected, "{origin}");
    }
}

#[test]
fn an_alert_has_a_single_answer() {
    let (mut screen, id) = asked(says(DialogKind::Alert, "https://example.com", "Hello"));
    assert!(!screen.exists(button("Cancel")));
    screen.press_key(Key::Enter);
    assert_eq!(screen.messages(), answers(id, [Answer::Accept]));
}

#[test]
fn a_question_can_be_answered_both_ways() {
    let (mut screen, id) = asked(says(DialogKind::Confirm, "https://example.com", "Sure?"));
    screen.click(button("OK"));
    screen.click(button("Cancel"));
    let expected = answers(id, [Answer::Accept, Answer::Refuse]);
    assert_eq!(screen.messages(), expected);
}

#[test]
fn a_page_that_talks_too_much_leaves_the_answers_in_sight() {
    for message in [
        "word ".repeat(5_000),
        "line\n".repeat(5_000),
        "x".repeat(20_000),
    ] {
        let (screen, _) = asked(says(DialogKind::Confirm, "https://example.com", &message));
        assert!(is_in_sight(&screen, "OK") && is_in_sight(&screen, "Cancel"));
        let dialog = screen.bounds(role(Role::AlertDialog));
        assert!(dialog.height < 320.0, "{dialog:?}");
    }
}

#[test]
fn the_words_of_a_page_cannot_turn_around() {
    let (screen, _) = asked(says(
        DialogKind::Alert,
        "https://example.com",
        "a\u{202e}b\u{200b}c",
    ));
    assert!(screen.exists("abc"));
}
