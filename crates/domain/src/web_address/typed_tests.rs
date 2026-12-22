use super::*;
use proptest::prelude::*;

fn typed(text: &str) -> TypedInput {
    classify(text, TypingContext::default())
}

fn address(url: &str) -> TypedInput {
    TypedInput::Address(url.into())
}

fn search(query: &str) -> TypedInput {
    TypedInput::Search(query.into())
}

#[test]
fn a_full_address_is_kept() {
    for (text, url) in [
        ("https://example.com/a?b=c#d", "https://example.com/a?b=c#d"),
        ("  HTTP://Example.com ", "http://example.com/"),
        ("https://example.com/a b", "https://example.com/a%20b"),
        ("https://intranet", "https://intranet/"),
        ("about:blank", "about:blank"),
        (
            "view-source:https://example.com",
            "view-source:https://example.com/",
        ),
        ("\u{feff}https://example.com/", "https://example.com/"),
    ] {
        assert_eq!(typed(text), address(url), "{text}");
    }
}

#[test]
fn a_public_host_is_loaded_over_https() {
    for (text, url) in [
        ("example.com", "https://example.com/"),
        ("Example.COM/Path", "https://example.com/Path"),
        ("//example.com/a", "https://example.com/a"),
        ("example.com?q=1", "https://example.com/?q=1"),
        ("example.com:8443/a", "https://example.com:8443/a"),
        ("example.com:", "https://example.com/"),
        ("example.com.", "https://example.com./"),
        ("docs.rs", "https://docs.rs/"),
        ("8.8.8.8", "https://8.8.8.8/"),
        ("[2606:4700::1]/x", "https://[2606:4700::1]/x"),
        ("münchen.de", "https://xn--mnchen-3ya.de/"),
        (
            "пример.рф/путь",
            "https://xn--e1afmkfd.xn--p1ai/%D0%BF%D1%83%D1%82%D1%8C",
        ),
        ("xn--e1afmkfd.xn--p1ai", "https://xn--e1afmkfd.xn--p1ai/"),
        (
            "en.wikipedia.org/wiki/New York",
            "https://en.wikipedia.org/wiki/New%20York",
        ),
        ("ada:secret@example.com", "https://ada:secret@example.com/"),
        ("ada@example.com/inbox", "https://ada@example.com/inbox"),
        ("example.com:443", "https://example.com/"),
    ] {
        assert_eq!(typed(text), address(url), "{text}");
    }
}

#[test]
fn a_local_host_is_loaded_over_http() {
    for (text, url) in [
        ("localhost", "http://localhost/"),
        ("localhost:3000", "http://localhost:3000/"),
        ("app.localhost:3000/a", "http://app.localhost:3000/a"),
        ("192.168.1.1", "http://192.168.1.1/"),
        ("10.0.0.2:8080/x", "http://10.0.0.2:8080/x"),
        ("[::1]", "http://[::1]/"),
        ("[::1]:8080", "http://[::1]:8080/"),
        ("printer.local", "http://printer.local/"),
        ("nas:5000", "http://nas:5000/"),
        ("router/", "http://router/"),
        ("example.com:80", "http://example.com/"),
    ] {
        assert_eq!(typed(text), address(url), "{text}");
    }
}

#[test]
fn http_is_assumed_when_the_user_turned_https_first_off() {
    let context = TypingContext {
        https_first: false,
        ..TypingContext::default()
    };
    assert_eq!(
        classify("example.com", context),
        address("http://example.com/")
    );
    assert_eq!(
        classify("https://example.com", context),
        address("https://example.com/")
    );
}

#[test]
fn words_are_searched() {
    for text in [
        "rust",
        "how to write rust",
        "what is example.com",
        "3.14",
        "1.2.3",
        "192.168.1.256",
        "node.js",
        "main.ts",
        "index.html",
        "e.g.",
        "hello.",
        "etc...",
        "and/or",
        "tcp/ip stack",
        "12:30",
        "john 3:16",
        "matthew:7",
        "ada@example.com",
        "@handle",
        "define:word",
        "site:example.com rust",
        "c++",
        "std::vector",
        "10/2",
        "C:/Users",
        "-example.com",
        "voilà.été",
        "你好。世界",
        "foo.b",
        "example..com",
        "example.com:99999",
        "a:b:c",
        "https://",
        "http:// example.com",
        "/shrug",
        "what's up?",
        "?",
        "#rust",
        "localhost 3000",
    ] {
        assert_eq!(typed(text), search(text), "{text}");
    }
}

#[test]
fn spaces_and_lines_of_a_search_are_tidied() {
    assert_eq!(typed("  rust \n  book\t2024 "), search("rust book 2024"));
    assert_eq!(typed("   "), search(""));
}

#[test]
fn an_address_cut_in_lines_is_joined() {
    assert_eq!(
        typed("https://example.com/a/\n  very/long/path"),
        address("https://example.com/a/very/long/path")
    );
    assert_eq!(
        typed("https://a.com\nhttps://b.com"),
        search("https://a.com https://b.com")
    );
}

#[test]
fn addresses_that_run_code_or_reach_inside_the_browser_are_only_searched() {
    for text in [
        "javascript:alert(1)",
        "JavaScript:alert(1)",
        " javascript:alert(1)",
        "java\nscript:alert(1)",
        "java\tscript:alert(1)",
        "javascript:99",
        "javascript://example.com/%0aalert(1)",
        "data:text/html,<script>alert(1)</script>",
        "vbscript:x",
        "blob:https://example.com/1",
        "chrome://quit",
        "devtools://devtools",
        "solstice:settings",
        "view-source:solstice://settings",
        "view-source:javascript:alert(1)",
        "about:config",
    ] {
        assert!(matches!(typed(text), TypedInput::Search(_)), "{text}");
    }
}

#[test]
fn paths_open_files() {
    let context = TypingContext {
        home: Some("/home/ada"),
        ..TypingContext::default()
    };
    for (text, url) in [
        ("/etc/hosts", "file:///etc/hosts"),
        ("/index.html", "file:///index.html"),
        (
            "~/My notes/a#1.html",
            "file:///home/ada/My%20notes/a%231.html",
        ),
        ("file:///tmp/a.html", "file:///tmp/a.html"),
        ("file:///tmp/a.html#top", "file:///tmp/a.html#top"),
    ] {
        assert_eq!(
            classify(text, context),
            TypedInput::File(url.into()),
            "{text}"
        );
    }
    assert_eq!(typed("~/notes.html"), search("~/notes.html"));
    assert_eq!(typed("file://server/share"), search("file://server/share"));
}

#[test]
fn other_applications_get_their_own_schemes() {
    for text in [
        "mailto:ada@example.com",
        "tel:+33123456789",
        "someapp://open/1",
        "magnet:?xt=1",
    ] {
        assert_eq!(typed(text), TypedInput::External(text.into()), "{text}");
    }
    assert_eq!(
        typed("tel: who invented it"),
        search("tel: who invented it")
    );
    assert_eq!(typed("mailto:"), search("mailto:"));
}

proptest! {
    #[test]
    fn only_addresses_that_may_be_opened_come_out(
        prefix in "(javascript|data|vbscript|java\tscript|Blob|https?|view-source|about|solstice|)",
        rest in "[:/]{0,3}\\PC{0,20}",
    ) {
        match typed(&format!("{prefix}{rest}")) {
            TypedInput::Address(url) => {
                let url = Url::parse(&url).unwrap();
                prop_assert!(matches!(url.scheme(), "http" | "https" | "about" | "view-source"));
            }
            TypedInput::File(url) => prop_assert!(url.starts_with("file:///")),
            TypedInput::External(url) => {
                let url = Url::parse(&url).unwrap();
                prop_assert!(!is_refused(url.scheme()), "{}", url);
            }
            TypedInput::Internal(url) => prop_assert!(url.starts_with("solstice://")),
            TypedInput::Search(_) => {}
        }
    }

    #[test]
    fn an_address_that_came_out_goes_back_in_unchanged(text in "[a-z0-9.:/@ -]{0,24}") {
        if let TypedInput::Address(url) = typed(&text) {
            prop_assert_eq!(typed(&url), TypedInput::Address(url));
        }
    }
}

/// Whoever holds the keyboard may go there. Links of web pages are judged elsewhere, and refused.
#[test]
fn a_page_of_the_browser_is_told_from_an_address_of_the_web() {
    for text in [
        "solstice://settings/privacy",
        " Solstice://Settings/Privacy ",
    ] {
        let page = TypedInput::Internal("solstice://settings/privacy".into());
        assert_eq!(typed(text), page, "{text}");
    }
}
