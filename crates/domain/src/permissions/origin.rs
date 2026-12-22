//! Who is asking: the unit of trust of the web.

use crate::web_address::{origin_of, same_site};
use std::fmt;
use url::{Host, Url};

/// `scheme://host[:port]`, in the one spelling used for comparisons and storage: lower case, no
/// default port, no path.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Origin {
    text: String,
    trust: Trust,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
enum Trust {
    /// Nobody on the way can change what is served.
    Encrypted,
    /// Served by this computer.
    Local,
    /// A file of this computer. Every file shares this origin.
    File,
    Exposed,
}

const FILE_ORIGIN: &str = "file://";

impl Origin {
    /// From an origin or from any address of the site. `None` for documents that belong to nobody,
    /// such as `data:` addresses and sandboxed frames.
    pub fn parse(address: &str) -> Option<Self> {
        let url = Url::parse(address.trim()).ok()?;
        if url.scheme() == "file" {
            return Some(Self {
                text: FILE_ORIGIN.into(),
                trust: Trust::File,
            });
        }
        let text = origin_of(address)?;
        let trust = if matches!(url.scheme(), "https" | "wss") {
            Trust::Encrypted
        } else if url.host().is_some_and(|host| is_loopback(&host)) {
            Trust::Local
        } else {
            Trust::Exposed
        };
        Some(Self { text, trust })
    }

    pub fn as_str(&self) -> &str {
        &self.text
    }

    /// Whether the page is what its author wrote: encrypted on the way, or never on the way.
    pub fn is_secure(&self) -> bool {
        self.trust != Trust::Exposed
    }

    /// Whether the origin designates one site. All local files share the same one.
    pub fn is_specific(&self) -> bool {
        self.trust != Trust::File
    }

    /// Whether what is typed in the page travels encrypted.
    pub fn is_encrypted(&self) -> bool {
        self.trust == Trust::Encrypted
    }

    /// Whether both belong to the same owner, whatever the scheme, port and sub-domain.
    pub fn is_same_site(&self, other: &Self) -> bool {
        same_site(&self.text, &other.text)
    }
}

impl fmt::Display for Origin {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.text)
    }
}

fn is_loopback(host: &Host<&str>) -> bool {
    match host {
        // Chromium resolves these names to this computer without asking any server.
        Host::Domain(name) => {
            let name = name.trim_end_matches('.');
            name == "localhost" || name.ends_with(".localhost")
        }
        Host::Ipv4(address) => address.is_loopback(),
        Host::Ipv6(address) => address.is_loopback(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn origin(address: &str) -> Origin {
        Origin::parse(address).unwrap()
    }

    #[test]
    fn different_spellings_of_a_site_give_the_same_origin() {
        for address in [
            "https://example.com",
            "https://example.com/",
            "https://EXAMPLE.com:443/some/path?q=1#top",
            " https://user:password@example.com ",
        ] {
            assert_eq!(origin(address).as_str(), "https://example.com", "{address}");
        }
    }

    #[test]
    fn scheme_host_and_port_all_matter() {
        let reference = origin("https://example.com");
        for other in [
            "http://example.com",
            "https://www.example.com",
            "https://example.com:8443",
            "https://example.com.evil.test",
        ] {
            assert_ne!(origin(other), reference, "{other}");
        }
    }

    #[test]
    fn documents_that_belong_to_nobody_have_no_origin() {
        for address in [
            "",
            "null",
            "example.com",
            "data:text/html,hi",
            "about:blank",
        ] {
            assert_eq!(Origin::parse(address), None, "{address}");
        }
    }

    #[test]
    fn encrypted_and_local_pages_are_secure() {
        for address in [
            "https://example.com",
            "http://localhost:3000",
            "http://app.localhost",
            "http://127.0.0.1:8080",
            "http://[::1]:8080",
            "file:///home/ada/page.html",
        ] {
            assert!(origin(address).is_secure(), "{address}");
        }
    }

    #[test]
    fn names_that_look_local_are_not_secure() {
        for address in [
            "http://example.com",
            "http://localhost.example.com",
            "http://notlocalhost",
            "http://192.168.1.10",
        ] {
            assert!(!origin(address).is_secure(), "{address}");
        }
    }

    #[test]
    fn a_site_includes_its_sub_domains_but_not_its_neighbours() {
        let login = origin("https://login.example.co.uk");
        assert!(login.is_same_site(&origin("http://www.example.co.uk:8080")));
        assert!(!login.is_same_site(&origin("https://other.co.uk")));
    }

    #[test]
    fn local_files_share_an_origin_that_designates_no_site() {
        let file = origin("file:///home/ada/page.html");
        assert_eq!(file, origin("file:///tmp/other.html"));
        assert!(!file.is_specific());
    }

    proptest! {
        #[test]
        fn normalising_twice_changes_nothing(
            address in r"(https?|file|wss|ftp)://[a-z0-9.-]{1,12}(:[0-9]{1,4})?(/[a-z]{0,5})?"
        ) {
            if let Some(origin) = Origin::parse(&address) {
                prop_assert_eq!(Origin::parse(origin.as_str()), Some(origin));
            }
        }

        #[test]
        fn arbitrary_text_never_panics(address in any::<String>()) {
            let _ = Origin::parse(&address);
        }
    }
}
