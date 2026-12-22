//! Questions with something to type.

use super::{REQUEST, asked, behind, given, on_enter, on_escape, title};
use crate::support::Screen;
use solstice_application::features::prompts::{Answer, PageQuestion};
use solstice_application::ports::engine::{DialogKind, Secret};
use solstice_ui::prelude::{Key, Role};
use solstice_ui::testing::{button, role};

pub(super) fn sign_in(realm: &str, proxy: bool) -> PageQuestion {
    sign_in_to("https://router.example.com/", false, realm, proxy)
}

pub(super) fn sign_in_to(url: &str, embedded: bool, realm: &str, proxy: bool) -> PageQuestion {
    PageQuestion::Authentication {
        request: REQUEST,
        url: url.into(),
        embedded,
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
    let ways: [fn(&mut Screen); 2] = [
        |screen| {
            screen.press_key(Key::Enter);
        },
        |screen| screen.click(button("Sign in")),
    ];
    for send in ways {
        let sent = given(sign_in("Router", false), |screen| {
            assert_eq!(title(screen), "Sign in to router.example.com");
            screen.type_text("ada");
            screen.press_key(Key::Tab);
            screen.type_text("open sesame");
            assert!(screen.messages().is_empty(), "nothing leaves before");
            send(screen);
        });
        assert_eq!(sent, login("ada", "open sesame"));
    }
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
    assert_eq!(behind(sign_in("Router", false), "Cancel"), Answer::Refuse);
    assert_eq!(on_escape(sign_in("Router", false)), Answer::Refuse);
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
        // The page is still the one before, which has nothing to do with it.
        let (screen, _) = asked(sign_in_to(url, false, "", false));
        assert_eq!(warned(&screen), exposed, "{url}");
    }
}

#[test]
fn a_page_that_makes_another_server_ask_for_a_password_is_named() {
    let suspicious = |screen: &Screen| {
        let warning = "example.com shows something that comes from there";
        screen.exists(role(Role::Label).containing(warning))
    };
    for (url, embedded, expected) in [
        ("https://cdn.elsewhere.example/pixel", true, true),
        ("https://example.com/private/chart", true, false),
        ("https://elsewhere.example/", false, false),
    ] {
        let (screen, _) = asked(sign_in_to(url, embedded, "", false));
        assert_eq!(suspicious(&screen), expected, "{url} {embedded}");
    }
}

#[test]
fn a_page_receives_the_text_it_asked_for() {
    let question = || PageQuestion::Dialog {
        request: REQUEST,
        kind: DialogKind::Prompt,
        origin: "https://example.com".into(),
        message: "What is your name?".into(),
        default_text: "Nobody".into(),
    };
    let text = |text: &str| Answer::Text(text.into());
    assert_eq!(on_enter(question()), text("Nobody"));
    let typed = given(question(), |screen| {
        screen.type_text("Ada");
        screen.click(button("OK"));
    });
    assert_eq!(typed, text("Ada"));
    assert_eq!(behind(question(), "Cancel"), Answer::Refuse);
}
