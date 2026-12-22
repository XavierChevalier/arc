//! Questions with something to type.

use super::{REQUEST, answers, asked, title};
use crate::stage::situations::{ask, open, reading};
use crate::support::{Screen, screen};
use solstice_application::features::prompts::{Answer, PageQuestion};
use solstice_application::ports::engine::{DialogKind, Secret};
use solstice_ui::prelude::{Key, Role};
use solstice_ui::testing::{button, role};

fn sign_in(realm: &str, proxy: bool) -> PageQuestion {
    PageQuestion::Authentication {
        request: REQUEST,
        host: "router.example.com".into(),
        realm: realm.into(),
        proxy,
    }
}

fn login(username: &str, password: &str) -> Answer {
    Answer::Login {
        username: username.into(),
        password: Secret::new(password),
    }
}

fn warned(screen: &Screen) -> bool {
    screen.exists(role(Role::Label).containing("your password could be read"))
}

#[test]
fn signing_in_sends_what_was_typed() {
    let (mut screen, id) = asked(sign_in("Router", false));
    assert_eq!(title(&screen), "Sign in to router.example.com");
    screen.type_text("ada");
    screen.press_key(Key::Tab);
    screen.type_text("open sesame");
    assert!(
        screen.messages().is_empty(),
        "nothing leaves before the end"
    );
    screen.press_key(Key::Enter);
    let expected = answers(id, [login("ada", "open sesame")]);
    assert_eq!(screen.messages(), expected);
    screen.click(button("Sign in"));
    assert_eq!(screen.messages().len(), 2, "the button does the same");
    assert_eq!(screen.messages()[1], screen.messages()[0]);
}

#[test]
fn a_password_shows_as_dots() {
    let (mut screen, _) = asked(sign_in("", false));
    screen.press_key(Key::Tab);
    screen.type_text("open sesame");
    assert!(!screen.dump().contains("open sesame"));
}

#[test]
fn signing_in_can_be_given_up() {
    let (mut screen, id) = asked(sign_in("Router", false));
    screen.type_text("ada");
    screen.click(button("Cancel"));
    screen.press_key(Key::Escape);
    let refused = answers(id, [Answer::Refuse, Answer::Refuse]);
    assert_eq!(screen.messages(), refused);
}

#[test]
fn what_the_server_says_is_put_in_its_mouth() {
    let (screen, _) = asked(sign_in("Solstice needs\nyour password", false));
    assert!(screen.exists("router.example.com says"));
    assert!(screen.exists("Solstice needs your password"));
    let (silent, _) = asked(sign_in("  ", false));
    assert!(!silent.exists("router.example.com says"));
}

#[test]
fn a_proxy_is_not_taken_for_the_site() {
    let (screen, _) = asked(sign_in("", true));
    assert_eq!(
        title(&screen),
        "The proxy router.example.com asks who you are"
    );
}

#[test]
fn an_exposed_connection_is_told_before_a_password_is_typed() {
    for (url, exposed) in [
        ("http://shop.example/", true),
        ("https://shop.example/", false),
        ("http://192.168.1.1/", false),
    ] {
        let (mut browser, _) = reading();
        let tab = open(&mut browser, url, "Page");
        ask(&mut browser, tab, sign_in("", false));
        assert_eq!(warned(&screen(browser)), exposed, "{url}");
    }
}

#[test]
fn a_page_receives_the_text_it_asked_for() {
    let (mut screen, id) = asked(PageQuestion::Dialog {
        request: REQUEST,
        kind: DialogKind::Prompt,
        origin: "https://example.com".into(),
        message: "What is your name?".into(),
        default_text: "Nobody".into(),
    });
    screen.press_key(Key::Enter);
    screen.type_text("Ada");
    screen.click(button("OK"));
    screen.click(button("Cancel"));
    let text = |text: &str| Answer::Text(text.into());
    let expected = answers(id, [text("Nobody"), text("Ada"), Answer::Refuse]);
    assert_eq!(screen.messages(), expected);
}
