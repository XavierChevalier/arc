//! Which addresses may be fetched, and from where.

use super::network::{is_loopback, is_public};
use solstice_application::ports::system::FetchError;
use url::{Host, Url};

/// An address that passed the checks that need no network.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Target {
    pub(super) url: Url,
    pub(super) reach: Reach,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Reach {
    /// This machine: never through a proxy.
    Loopback,
    Anywhere,
    /// The name must also resolve to a public address.
    PublicOnly,
}

impl Target {
    /// Checks an address, given by `from_page` when the user did not choose it. Redirects go
    /// through here as well.
    pub(super) fn check(mut url: Url, from_page: Option<&str>) -> Result<Self, FetchError> {
        let host = url.host().ok_or(FetchError::InvalidAddress)?;
        let loopback = is_loopback(&host);
        match url.scheme() {
            "https" => {}
            "http" if loopback => {}
            "http" => return Err(FetchError::NotSecure),
            _ => return Err(FetchError::InvalidAddress),
        }
        let trusted = from_page.is_none_or(|page| same_host(page, &url));
        if !trusted && (loopback || is_private_literal(&host)) {
            return Err(FetchError::PrivateAddress);
        }
        if from_page.is_some() {
            // A page could otherwise make us log in somewhere.
            let _ = url.set_username("").and_then(|()| url.set_password(None));
        }
        let reach = match (loopback, trusted) {
            (true, _) => Reach::Loopback,
            (false, true) => Reach::Anywhere,
            (false, false) => Reach::PublicOnly,
        };
        Ok(Self { url, reach })
    }
}

fn is_private_literal(host: &Host<&str>) -> bool {
    match host {
        Host::Domain(_) => false,
        Host::Ipv4(address) => !is_public((*address).into()),
        Host::Ipv6(address) => !is_public((*address).into()),
    }
}

fn same_host(page: &str, url: &Url) -> bool {
    Url::parse(page).is_ok_and(|page| page.host().is_some() && page.host() == url.host())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(url: &str, from_page: Option<&str>) -> Result<Reach, FetchError> {
        Target::check(Url::parse(url).unwrap(), from_page).map(|target| target.reach)
    }

    #[test]
    fn the_user_may_reach_anything_secure() {
        assert_eq!(check("https://example.com/feed", None), Ok(Reach::Anywhere));
        assert_eq!(check("https://192.168.1.4/feed", None), Ok(Reach::Anywhere));
    }

    #[test]
    fn clear_connections_stay_on_this_machine() {
        assert_eq!(check("http://localhost:8000/", None), Ok(Reach::Loopback));
        assert_eq!(check("http://[::1]/", None), Ok(Reach::Loopback));
        assert_eq!(
            check("http://example.com/", None),
            Err(FetchError::NotSecure)
        );
    }

    #[test]
    fn other_schemes_are_refused() {
        for url in ["file:///etc/passwd", "ftp://example.com/", "data:,x"] {
            assert_eq!(check(url, None), Err(FetchError::InvalidAddress), "{url}");
        }
    }

    #[test]
    fn a_page_cannot_reach_the_private_network() {
        let page = Some("https://evil.test/");
        for url in [
            "https://192.168.1.1/",
            "https://169.254.169.254/latest",
            // The same machine, written as one number.
            "https://2130706433/",
            "https://[::ffff:10.0.0.1]/",
            "http://localhost:631/",
        ] {
            assert_eq!(check(url, page), Err(FetchError::PrivateAddress), "{url}");
        }
        assert_eq!(check("https://cdn.test/i.png", page), Ok(Reach::PublicOnly));
    }

    #[test]
    fn a_page_of_the_private_network_reaches_its_own_host() {
        let page = Some("https://192.168.1.4:8080/admin");
        assert_eq!(
            check("https://192.168.1.4/icon.png", page),
            Ok(Reach::Anywhere)
        );
        assert_eq!(
            check("https://192.168.1.5/icon.png", page),
            Err(FetchError::PrivateAddress)
        );
    }

    #[test]
    fn a_page_cannot_provide_credentials() {
        let url = Url::parse("https://ada:secret@example.com/").unwrap();
        let target = Target::check(url, Some("https://evil.test/")).unwrap();
        assert_eq!(target.url.as_str(), "https://example.com/");
    }
}
