use super::*;
use crate::web_address::{TypedInput, TypingContext, classify};
use proptest::prelude::*;

#[test]
fn the_scheme_and_a_lone_slash_are_left_out() {
    for (url, shown) in [
        ("https://example.com/", "example.com"),
        ("http://example.com/", "example.com"),
        ("https://www.example.com/a?b=c#d", "www.example.com/a?b=c#d"),
        ("https://example.com/?q=1", "example.com/?q=1"),
        ("https://EXAMPLE.com", "example.com"),
        ("https://xn--mnchen-3ya.de/", "münchen.de"),
        ("http://localhost:3000/x", "localhost:3000/x"),
        ("about:blank", "about:blank"),
        ("file:///home/ada/notes%C3%A9.html", "/home/ada/notesé.html"),
        ("ftp://example.com/a", "ftp://example.com/a"),
        ("just words", "just words"),
    ] {
        assert_eq!(display_address(url), shown, "{url}");
    }
}

#[test]
fn the_path_is_decoded_when_that_is_unambiguous() {
    for (url, shown) in [
        ("https://a.fr/caf%C3%A9", "a.fr/café"),
        ("https://a.fr/%e6%9d%b1%E4%BA%AC", "a.fr/東京"),
        ("https://a.fr/a%2Fb%20c%3Fd", "a.fr/a%2Fb%20c%3Fd"),
        ("https://a.fr/%FF%7Ea%2Db", "a.fr/%FF~a-b"),
        ("https://a.fr/%%330", "a.fr/%%330"),
        ("https://a.fr/100%", "a.fr/100%"),
        ("https://a.fr/%C3", "a.fr/%C3"),
        ("https://a.fr/?q=%C3%A9t%C3%A9#%C3%A0", "a.fr/?q=été#à"),
    ] {
        assert_eq!(display_address(url), shown, "{url}");
    }
}

#[test]
fn characters_that_hide_or_reorder_text_stay_encoded() {
    for escaped in ["%E2%80%AE", "%E2%80%8B", "%C2%A0", "%E3%85%A4", "%0A"] {
        let url = format!("https://example.com/a{escaped}b");
        assert_eq!(display_address(&url), format!("example.com/a{escaped}b"));
    }
}

#[test]
fn a_user_name_is_never_shown() {
    assert_eq!(
        display_address("https://bank.com:secret@evil.example/login"),
        "evil.example/login"
    );
    assert_eq!(
        address_for_editing("https://bank.com@evil.example/"),
        "https://evil.example"
    );
}

#[test]
fn hosts_are_shown_in_their_script_unless_they_could_deceive() {
    for (host, shown) in [
        ("www.xn--mnchen-3ya.de", "münchen.de"),
        ("xn--e1afmkfd.xn--p1ai", "пример.рф"),
        // Cyrillic letters that spell a Latin word.
        ("xn--80ak6aa92e.com", "xn--80ak6aa92e.com"),
        ("xn--pypal-4ve.com", "xn--pypal-4ve.com"),
        ("xn--.com", "xn--.com"),
        ("www.example.com", "example.com"),
    ] {
        assert_eq!(display_host(host), shown, "{host}");
    }
}

#[test]
fn the_brief_form_drops_www_as_well() {
    for (url, brief) in [
        ("https://www.example.com/a", "example.com/a"),
        ("https://www.example.com/", "example.com"),
        ("http://www.example.com:8080/", "example.com:8080"),
        ("https://www.com/", "www.com"),
        ("https://www.xn--mnchen-3ya.de/%C3%A9", "münchen.de/é"),
    ] {
        assert_eq!(brief_address(url), brief, "{url}");
    }
}

#[test]
fn the_text_to_edit_keeps_the_scheme() {
    assert_eq!(
        address_for_editing("http://example.com/caf%C3%A9"),
        "http://example.com/café"
    );
    assert_eq!(address_for_editing("about:blank"), "about:blank");
}

fn web_address() -> impl Strategy<Value = String> {
    (
        "[a-z]{1,8}(\\.[a-z]{1,8}){0,2}\\.(com|org|fr|io)",
        "(:[1-5][0-9]{3})?",
        "(/([a-zA-Z0-9~._-]|%C3%A9|%2F|%20|é|東|\u{202e}){0,8}){0,3}",
        "(\\?[a-z]{1,3}=([a-z0-9&=+]|%26|%C3%A8){0,8})?",
        "(#[a-z0-9%é]{0,6})?",
    )
        .prop_map(|(host, port, path, query, fragment)| {
            let url = format!("https://{host}{port}{path}{query}{fragment}");
            Url::parse(&url).unwrap().into()
        })
}

proptest! {
    #[test]
    fn typing_what_is_displayed_leads_back_to_the_page(url in web_address()) {
        let shown = display_address(&url);
        let TypedInput::Address(again) = classify(&shown, TypingContext::default()) else {
            return Err(TestCaseError::fail(format!("{shown} is not an address")));
        };
        prop_assert_eq!(display_address(&again), shown);
        prop_assert_eq!(classify(&address_for_editing(&url), TypingContext::default()),
            TypedInput::Address(again));
    }

    #[test]
    fn any_text_can_be_displayed(text in "\\PC{0,40}") {
        let _ = display_address(&text);
        let _ = display_host(&text);
        let _ = brief_address(&text);
    }

    #[test]
    fn hidden_characters_never_reach_the_screen(c in any::<char>()) {
        let mut encoded = String::new();
        push_escaped(&mut encoded, c.encode_utf8(&mut [0; 4]).as_bytes());
        let shown = display_address(&format!("https://example.com/{encoded}"));
        prop_assert!(!shown.chars().any(|c| c.is_control() || c.is_whitespace()));
        let hidden = ['\u{202e}', '\u{200b}', '\u{feff}', '\u{2066}'];
        prop_assert!(!shown.contains(hidden));
    }
}
