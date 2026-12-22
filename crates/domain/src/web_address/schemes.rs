//! Which schemes load in a page, which belong to another application, and which are refused.

use url::Url;

/// Scheme of the pages of the browser itself. Web pages can never open one.
pub const INTERNAL_SCHEME: &str = "solstice";

/// Schemes that run code, read local data or reach inside the engine. Neither a page nor the
/// keyboard may navigate to them.
const REFUSED: &[&str] = &[
    "blob",
    "chrome",
    "chrome-devtools",
    "chrome-error",
    "chrome-extension",
    "chrome-search",
    "chrome-untrusted",
    "data",
    "devtools",
    "externalfile",
    "filesystem",
    "javascript",
    "livescript",
    "mhtml",
    "mocha",
    "shell",
    "vbscript",
    "view-source",
    "ws",
    "wss",
    INTERNAL_SCHEME,
];

/// Schemes without `//` that everybody recognises as "open the other application".
const EXTERNAL: &[&str] = &[
    "bitcoin",
    "callto",
    "facetime",
    "facetime-audio",
    "ftp",
    "ftps",
    "geo",
    "irc",
    "ircs",
    "magnet",
    "mailto",
    "maps",
    "matrix",
    "news",
    "nntp",
    "sftp",
    "sip",
    "sips",
    "skype",
    "sms",
    "ssh",
    "tel",
    "webcal",
    "xmpp",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Frame {
    Main,
    /// An `iframe`: it cannot change what the address bar says.
    Sub,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum NavigationVerdict {
    Load,
    /// Hand over to the application registered for the scheme, once the user agreed.
    External,
    Refuse,
}

/// May the page at `from` open `url`? `from` is `None` when the browser itself navigates.
pub fn navigation_verdict(url: &str, from: Option<&str>, frame: Frame) -> NavigationVerdict {
    let Ok(parsed) = Url::parse(url.trim()) else {
        return NavigationVerdict::Refuse;
    };
    let loads = match parsed.scheme() {
        "http" | "https" => true,
        "about" => match parsed.path() {
            "blank" => true,
            "srcdoc" => frame == Frame::Sub,
            _ => false,
        },
        // Generated documents (previews, exports) open in tabs; their origin stays visible.
        "blob" => !parsed.path().starts_with("null"),
        // On top, a data address would be a page of unknown origin: a phishing classic.
        "data" => frame == Frame::Sub,
        // Only a local document may lead to another one.
        "file" => from.is_none_or(|from| has_scheme(from, "file")),
        "view-source" | INTERNAL_SCHEME => from.is_none(),
        scheme if is_refused(scheme) => false,
        _ => return NavigationVerdict::External,
    };
    if loads {
        NavigationVerdict::Load
    } else {
        NavigationVerdict::Refuse
    }
}

fn has_scheme(url: &str, scheme: &str) -> bool {
    Url::parse(url.trim()).is_ok_and(|url| url.scheme() == scheme)
}

/// Expects a lower-case scheme.
pub(super) fn is_refused(scheme: &str) -> bool {
    REFUSED.contains(&scheme)
}

/// Expects a lower-case scheme.
pub(super) fn is_external(scheme: &str) -> bool {
    EXTERNAL.contains(&scheme)
}

#[cfg(test)]
mod tests {
    use super::*;
    use NavigationVerdict::{External, Load, Refuse};

    const PAGE: Option<&str> = Some("https://example.com/");

    #[test]
    fn a_page_opens_the_web_and_hands_the_rest_over() {
        for (url, verdict) in [
            ("https://example.org/", Load),
            ("http://example.org/", Load),
            ("about:blank", Load),
            ("blob:https://example.com/1", Load),
            ("mailto:ada@example.com", External),
            ("tel:+33123456789", External),
            ("vscode://file/a", External),
            ("javascript:alert(1)", Refuse),
            ("JavaScript:alert(1)", Refuse),
            ("java\nscript:alert(1)", Refuse),
            ("chrome://settings", Refuse),
            ("solstice://settings", Refuse),
            ("view-source:https://example.com", Refuse),
            ("about:srcdoc", Refuse),
            ("about:config", Refuse),
            ("relative/path", Refuse),
        ] {
            assert_eq!(navigation_verdict(url, PAGE, Frame::Main), verdict, "{url}");
        }
    }

    #[test]
    fn data_loads_only_inside_a_frame() {
        let url = "data:text/html,hello";
        assert_eq!(navigation_verdict(url, PAGE, Frame::Main), Refuse);
        assert_eq!(navigation_verdict(url, PAGE, Frame::Sub), Load);
    }

    #[test]
    fn only_a_local_document_or_the_user_opens_a_file() {
        let file = "file:///home/ada/b.html";
        assert_eq!(navigation_verdict(file, PAGE, Frame::Main), Refuse);
        assert_eq!(navigation_verdict(file, PAGE, Frame::Sub), Refuse);
        assert_eq!(
            navigation_verdict(file, Some("file:///home/ada/a.html"), Frame::Main),
            Load
        );
        assert_eq!(navigation_verdict(file, None, Frame::Main), Load);
    }

    #[test]
    fn the_browser_may_open_its_own_pages() {
        assert_eq!(
            navigation_verdict("solstice://library", None, Frame::Main),
            Load
        );
        assert_eq!(
            navigation_verdict("javascript:1", None, Frame::Main),
            Refuse
        );
    }
}
