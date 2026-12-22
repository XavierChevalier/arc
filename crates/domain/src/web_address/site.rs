//! Which hosts belong together.

use super::host::host_of;
use super::known_names::shared_suffix_len;
use url::Url;

/// The part of a host its owner registered: `docs.example.co.uk` → `example.co.uk`.
///
/// Numeric addresses, single names and shared suffixes are returned whole.
pub fn site_of_host(host: &str) -> &str {
    let host = host.trim_end_matches('.');
    let is_number = host.starts_with('[') || host.parse::<std::net::Ipv4Addr>().is_ok();
    if is_number {
        return host;
    }
    let lower = host.to_ascii_lowercase();
    let labels: Vec<&str> = lower.split('.').collect();
    let wanted = shared_suffix_len(&labels) + 1;
    let Some(skipped) = labels.len().checked_sub(wanted) else {
        return host;
    };
    // Lower-casing ASCII does not move bytes, so offsets in `lower` are valid in `host`.
    let start: usize = labels[..skipped].iter().map(|label| label.len() + 1).sum();
    &host[start..]
}

pub fn site_of(url: &str) -> Option<String> {
    host_of(url).map(|host| site_of_host(&host).to_owned())
}

/// Do two addresses belong to the same owner? The scheme is not compared: a site that moves from
/// http to https is still itself. Addresses without a host are never on the same site.
pub fn same_site(a: &str, b: &str) -> bool {
    match (site_of(a), site_of(b)) {
        (Some(a), Some(b)) => a == b,
        _ => false,
    }
}

/// `https://example.com:8443`, the unit of permissions and storage. `None` when the address has
/// no origin it could share with another one, like `about:blank` or a file.
pub fn origin_of(url: &str) -> Option<String> {
    let origin = Url::parse(url.trim()).ok()?.origin();
    origin.is_tuple().then(|| origin.ascii_serialization())
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn the_site_is_the_registered_name() {
        for (host, site) in [
            ("example.com", "example.com"),
            ("a.b.example.com", "example.com"),
            ("news.bbc.co.uk", "bbc.co.uk"),
            ("www.example.com.au", "example.com.au"),
            ("WWW.Example.COM", "Example.COM"),
            ("localhost", "localhost"),
            ("co.uk", "co.uk"),
            ("192.168.1.1", "192.168.1.1"),
            ("[::1]", "[::1]"),
        ] {
            assert_eq!(site_of_host(host), site, "{host}");
        }
    }

    #[test]
    fn customers_of_a_hosting_service_are_separate_sites() {
        assert!(!same_site(
            "https://ada.github.io/",
            "https://bob.github.io/"
        ));
        assert!(same_site(
            "https://ada.github.io/a",
            "https://ada.github.io/b"
        ));
    }

    #[test]
    fn sub_domains_and_schemes_do_not_split_a_site() {
        assert!(same_site(
            "http://example.com",
            "https://docs.example.com/x"
        ));
        assert!(!same_site("https://example.com", "https://example.org"));
        assert!(!same_site("about:blank", "about:blank"));
    }

    #[test]
    fn the_origin_omits_the_default_port() {
        assert_eq!(
            origin_of("https://Example.com:443/a?b#c").as_deref(),
            Some("https://example.com")
        );
        assert_eq!(
            origin_of("http://localhost:3000/").as_deref(),
            Some("http://localhost:3000")
        );
        assert_eq!(origin_of("about:blank"), None);
        assert_eq!(origin_of("not an address"), None);
    }

    proptest! {
        #[test]
        fn the_site_of_a_site_is_itself(host in "([a-z]{1,8}\\.){0,4}[a-z]{2,5}") {
            let site = site_of_host(&host);
            prop_assert!(host.ends_with(site));
            prop_assert_eq!(site_of_host(site), site);
        }
    }
}
