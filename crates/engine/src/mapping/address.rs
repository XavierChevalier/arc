//! Which addresses may be opened, by whom, and where they belong.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use url::{Host, Url};

/// Address under which this crate shows the developer tools of a page.
const DEVTOOLS_PREFIX: &str = "devtools://inspect/";

/// The part of Chromium that shows PDF documents. It puts it in a frame of its own around them.
const DOCUMENT_VIEWER: &str = "chrome-extension://mhjfbmdgcfjbbpaeojofohoefgiehjai/";

/// What to do with a navigation started by a page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Verdict {
    Allowed,
    /// Another application understands this address.
    External,
    /// Local files and internal pages are out of reach of the web.
    Refused,
}

pub(crate) fn devtools_address(raw_tab: u64) -> String {
    format!("{DEVTOOLS_PREFIX}{raw_tab}")
}

pub(crate) fn inspected_tab(address: &str) -> Option<u64> {
    address.strip_prefix(DEVTOOLS_PREFIX)?.parse().ok()
}

/// Whether a frame may show this internal page, whatever is around it. Chromium itself keeps sites
/// from opening the viewer: it only starts for a document that arrived.
pub(crate) fn shows_a_document(address: &str) -> bool {
    address.starts_with(DOCUMENT_VIEWER)
}

/// Judges a navigation the page `from` wants to make to `to`.
pub(crate) fn judge(from: &str, to: &str) -> Verdict {
    let scheme = scheme(to);
    match scheme.as_str() {
        "http" | "https" | "about" | "blob" | "data" | "javascript" | "ws" | "wss" => {
            Verdict::Allowed
        }
        "file" | "filesystem" if self::scheme(from) == "file" => Verdict::Allowed,
        "view-source" | "file" | "filesystem" | "devtools" | "" => Verdict::Refused,
        internal if internal.starts_with("chrome") => Verdict::Refused,
        _ => Verdict::External,
    }
}

/// Whether the user may open this address. A script pasted in the address bar would run with the
/// identity of the current site, so `javascript:` is refused.
pub(crate) fn user_may_open(address: &str) -> bool {
    scheme(address) != "javascript"
}

/// `scheme://host[:port]` for sites, nothing for files, `data:` and the like.
pub(crate) fn site_origin(address: &str) -> Option<String> {
    let url = Url::parse(address).ok()?;
    if !matches!(url.scheme(), "http" | "https") {
        return None;
    }
    let origin = url.origin();
    origin.is_tuple().then(|| origin.ascii_serialization())
}

pub(crate) fn host(address: &str) -> Option<String> {
    Url::parse(address).ok()?.host_str().map(str::to_owned)
}

/// Whether passwords may be handled for this origin: nobody on the way can read or alter it.
pub(crate) fn keeps_secrets(origin: &str) -> bool {
    Url::parse(origin).is_ok_and(|url| match url.scheme() {
        "https" => true,
        "http" => url.host().is_some_and(|host| is_loopback(&host)),
        _ => false,
    })
}

/// `host` itself or one of its sub-domains.
pub(crate) fn belongs_to(candidate: &str, host: &str) -> bool {
    let host = host.trim_start_matches('.');
    !host.is_empty()
        && (candidate.eq_ignore_ascii_case(host)
            || candidate
                .len()
                .checked_sub(host.len())
                .filter(|start| candidate.is_char_boundary(*start))
                .is_some_and(|start| {
                    candidate[..start].ends_with('.')
                        && candidate[start..].eq_ignore_ascii_case(host)
                }))
}

/// Names compare as they are: `Host` has already put them in lower case.
fn is_under(name: &str, parent: &str) -> bool {
    name.strip_suffix(parent)
        .is_some_and(|rest| rest.ends_with('.'))
}

pub(crate) fn is_loopback(host: &Host<&str>) -> bool {
    match host {
        Host::Domain(name) => *name == "localhost" || is_under(name, "localhost"),
        Host::Ipv4(address) => address.is_loopback(),
        Host::Ipv6(address) => address.is_loopback(),
    }
}

/// The machine itself or its local network.
pub(crate) fn is_local(host: &Host<&str>) -> bool {
    is_loopback(host)
        || match host {
            Host::Domain(name) => is_under(name, "local"),
            Host::Ipv4(address) => is_local_ip(IpAddr::V4(*address)),
            Host::Ipv6(address) => is_local_ip(IpAddr::V6(*address)),
        }
}

fn is_local_ip(address: IpAddr) -> bool {
    let v4 = |address: Ipv4Addr| address.is_private() || address.is_link_local();
    let v6 = |address: Ipv6Addr| address.is_unique_local() || address.is_unicast_link_local();
    match address {
        IpAddr::V4(address) => v4(address),
        IpAddr::V6(address) => address.to_ipv4_mapped().map_or_else(|| v6(address), v4),
    }
}

pub(crate) fn scheme(address: &str) -> String {
    let address = address.trim_start_matches(|character: char| character <= ' ');
    address
        .split_once(':')
        .map(|(scheme, _)| scheme)
        .filter(|scheme| {
            scheme.starts_with(|first: char| first.is_ascii_alphabetic())
                && scheme
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c))
        })
        .unwrap_or_default()
        .to_ascii_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn a_site_cannot_reach_local_files_nor_internal_pages() {
        for target in [
            "file:///etc/passwd",
            "FILE:///etc/passwd",
            " file:///etc/passwd",
            "chrome://settings",
            "devtools://inspect/1",
            "view-source:https://example.com",
            "no scheme",
        ] {
            assert_eq!(
                judge("https://example.com", target),
                Verdict::Refused,
                "{target}"
            );
        }
    }

    #[test]
    fn only_the_viewer_of_documents_is_let_in_a_frame() {
        assert!(shows_a_document(
            "chrome-extension://mhjfbmdgcfjbbpaeojofohoefgiehjai/index.html"
        ));
        for other in [
            "chrome-extension://aapbdbdomjkkjkaonfhkkikfgjllcleb/index.html",
            "chrome-extension://mhjfbmdgcfjbbpaeojofohoefgiehjai.example/",
            "chrome://settings",
            "https://example.com/chrome-extension://mhjfbmdgcfjbbpaeojofohoefgiehjai/",
        ] {
            assert!(!shows_a_document(other), "{other}");
        }
    }

    #[test]
    fn a_local_file_may_link_to_another() {
        assert_eq!(
            judge("file:///tmp/a.html", "file:///tmp/b.html"),
            Verdict::Allowed
        );
    }

    #[test]
    fn unknown_schemes_belong_to_other_applications() {
        for target in ["mailto:ada@example.com", "zoommtg://join", "web+solstice:x"] {
            assert_eq!(
                judge("https://example.com", target),
                Verdict::External,
                "{target}"
            );
        }
    }

    #[test]
    fn the_user_cannot_be_tricked_into_running_a_script_in_a_site() {
        assert!(!user_may_open("  JavaScript:alert(1)"));
        assert!(user_may_open("https://example.com/?q=javascript:"));
    }

    #[test]
    fn an_origin_keeps_only_an_unusual_port() {
        assert_eq!(
            site_origin("https://a.example:443/x?y").unwrap(),
            "https://a.example"
        );
        assert_eq!(
            site_origin("http://localhost:8080/").unwrap(),
            "http://localhost:8080"
        );
        assert_eq!(site_origin("data:text/html,x"), None);
        assert_eq!(site_origin("file:///tmp"), None);
    }

    #[test]
    fn passwords_need_encryption_or_this_very_machine() {
        assert!(keeps_secrets("https://bank.example"));
        assert!(keeps_secrets("http://localhost:3000"));
        assert!(keeps_secrets("http://127.0.0.1"));
        assert!(!keeps_secrets("http://bank.example"));
        assert!(!keeps_secrets("http://localhost.evil.example"));
        assert!(!keeps_secrets("null"));
    }

    #[test]
    fn a_host_covers_its_sub_domains_only() {
        assert!(belongs_to("news.example.com", "example.com"));
        assert!(belongs_to("Example.com", "example.com"));
        assert!(!belongs_to("badexample.com", "example.com"));
        assert!(!belongs_to("example.com.evil", "example.com"));
        assert!(!belongs_to("example.com", ""));
    }

    #[test]
    fn the_address_of_the_developer_tools_names_the_inspected_page() {
        assert_eq!(inspected_tab(&devtools_address(42)), Some(42));
        assert_eq!(inspected_tab("devtools://devtools/bundled/x.html"), None);
    }

    proptest! {
        #[test]
        fn matching_a_host_never_panics(candidate in ".*", host in ".*") {
            let _ = belongs_to(&candidate, &host);
        }

        #[test]
        fn any_sub_domain_belongs_to_its_host(label in "[a-z]{1,8}", host in "[a-z]{1,8}\\.[a-z]{2,3}") {
            let candidate = format!("{label}.{host}");
            let glued = format!("{label}{host}");
            prop_assert!(belongs_to(&candidate, &host));
            prop_assert!(!belongs_to(&glued, &host));
        }
    }
}
