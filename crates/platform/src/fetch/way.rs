//! The way to the network that the user chose for the whole computer.
//!
//! Chromium follows the settings of the desktop by itself. What the browser fetches must not take
//! another way: it would show to the network, or to the sites, what these settings hide.

use solstice_application::ports::system::FetchError;
use std::fmt::Debug;
use ureq::Proxy;

const STRAIGHT: &str = "direct://";

/// Knows the settings of the desktop.
pub(crate) trait Ways: Debug + Send + Sync {
    /// The proxies for an address, the best one first, written `http://proxy.example:8080` or
    /// `direct://`. Empty when the desktop has no say in it.
    ///
    /// # Errors
    /// When there may be a proxy, but nobody knows which.
    fn to(&self, url: &str) -> Result<Vec<String>, FetchError>;
}

/// A desktop without settings of its own.
#[cfg(not(target_os = "linux"))]
#[derive(Debug, Default)]
pub(crate) struct NoWays;

#[cfg(not(target_os = "linux"))]
impl Ways for NoWays {
    fn to(&self, _url: &str) -> Result<Vec<String>, FetchError> {
        Ok(Vec::new())
    }
}

/// `None` to go straight.
pub(super) fn proxy_among(ways: &[String]) -> Result<Option<Proxy>, FetchError> {
    for way in ways {
        if way == STRAIGHT {
            return Ok(None);
        }
        let is_known = way.starts_with("http://") || way.starts_with("https://");
        if let Some(proxy) = is_known.then(|| Proxy::new(way).ok()).flatten() {
            return Ok(Some(proxy));
        }
    }
    if ways.is_empty() {
        return Ok(None);
    }
    // Going straight would be worse than not going.
    Err(FetchError::Network("no way through this proxy".into()))
}

#[cfg(test)]
pub(super) mod testing {
    use super::{FetchError, Ways};

    /// Tells the same proxies for every address.
    #[derive(Debug, Default)]
    pub(in crate::fetch) struct Desktop(pub(in crate::fetch) Vec<String>);

    impl Ways for Desktop {
        fn to(&self, _url: &str) -> Result<Vec<String>, FetchError> {
            Ok(self.0.clone())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::client::Client;
    use super::testing::Desktop;
    use super::*;
    use solstice_application::ports::system::{FetchPurpose, FetchRequest, Fetched};
    use std::io::{BufRead, BufReader};
    use std::net::TcpListener;
    use std::thread;

    /// Fetches an icon behind a desktop that has only this proxy.
    fn fetch_through(way: String) -> Result<Fetched, FetchError> {
        let request = FetchRequest {
            url: "https://hidden.example/icon.png".into(),
            purpose: FetchPurpose::Favicon,
            from_page: None,
        };
        let client = Client::with(None, Box::new(Desktop(vec![way])));
        client.exchange(&request, request.purpose.into(), &|| false)
    }

    #[test]
    fn a_fetch_takes_the_way_that_the_user_chose() {
        let proxy = TcpListener::bind("127.0.0.1:0").unwrap();
        let way = format!("http://{}", proxy.local_addr().unwrap());
        let asked = thread::spawn(move || {
            let (stream, _) = proxy.accept().unwrap();
            let mut line = String::new();
            BufReader::new(stream).read_line(&mut line).unwrap();
            line
        });
        // This proxy hangs up as soon as it knows what is wanted.
        assert!(fetch_through(way).is_err());
        assert!(asked.join().unwrap().contains("hidden.example:443"));
    }

    #[test]
    fn a_fetch_does_not_go_straight_when_the_proxy_is_of_no_use() {
        let way = "socks5://127.0.0.1:9050".to_owned();
        let refusal = proxy_among(std::slice::from_ref(&way)).err();
        assert_eq!(fetch_through(way).err(), refusal);
    }

    fn among(ways: &[&str]) -> Result<Option<String>, FetchError> {
        let ways: Vec<String> = ways.iter().map(|way| (*way).to_owned()).collect();
        let proxy = proxy_among(&ways)?;
        Ok(proxy.map(|proxy| proxy.uri().to_string()))
    }

    #[test]
    fn the_first_proxy_we_can_talk_to_is_taken() {
        let expected = Ok(Some("http://proxy.example:8080/".to_owned()));
        assert_eq!(among(&["http://proxy.example:8080"]), expected);
        let several = ["socks5://a.example:1080", "http://proxy.example:8080"];
        assert_eq!(among(&several), expected);
    }

    #[test]
    fn going_straight_takes_a_desktop_that_says_so_or_says_nothing() {
        assert_eq!(among(&[]), Ok(None));
        assert_eq!(among(&["direct://"]), Ok(None));
        let last_resort = ["socks5://a.example:1080", "direct://"];
        assert_eq!(among(&last_resort), Ok(None));
    }

    #[test]
    fn a_proxy_we_cannot_talk_to_is_not_avoided() {
        assert!(among(&["socks5://a.example:1080"]).is_err());
        assert!(among(&["http://"]).is_err());
    }
}
