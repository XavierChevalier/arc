//! One exchange with a web server, from the address to the bytes.

use super::network::is_public;
use super::target::{Reach, Target};
use super::way::{Ways, proxy_among};
use solstice_application::ports::system::{FetchError, FetchPurpose, FetchRequest, Fetched};
use std::io::{self, Read};
use std::time::{Duration, Instant};
use ureq::config::Config;
use ureq::http::{Response, Uri, header};
use ureq::tls::{RootCerts, TlsConfig};
use ureq::unversioned::resolver::{DefaultResolver, ResolvedSocketAddrs, Resolver};
use ureq::unversioned::transport::{DefaultConnector, NextTimeout};
use ureq::{Agent, Body, Error, Proxy};
use url::Url;

const MAX_REDIRECTS: usize = 5;
const MAX_HEADERS: usize = 64 * 1024;
/// Says nothing about the user, their system or their browser.
const USER_AGENT: &str = "Mozilla/5.0 (compatible)";

#[derive(Clone, Copy, Debug)]
pub(super) struct Limits {
    pub(super) max_bytes: u64,
    pub(super) timeout: Duration,
}

impl From<FetchPurpose> for Limits {
    fn from(purpose: FetchPurpose) -> Self {
        Self {
            max_bytes: purpose.max_bytes(),
            timeout: purpose.timeout(),
        }
    }
}

/// Keeps connections open for a while: suggestions ask the same server at each keystroke.
#[derive(Debug)]
pub(super) struct Client {
    loopback: Agent,
    anywhere: Agent,
    public_only: Agent,
    /// From the environment, which wins over the settings of the desktop.
    proxy: Option<Proxy>,
    ways: Box<dyn Ways>,
}

impl Client {
    pub(super) fn new(ways: Box<dyn Ways>) -> Self {
        Self::with(Proxy::try_from_env(), ways)
    }

    pub(super) fn with(proxy: Option<Proxy>, ways: Box<dyn Ways>) -> Self {
        let config = Agent::config_builder()
            // Each step is checked by `exchange`.
            .max_redirects(0)
            .max_redirects_will_error(false)
            .http_status_as_error(false)
            .user_agent(USER_AGENT)
            .max_response_header_size(MAX_HEADERS)
            .tls_config(
                TlsConfig::builder()
                    .root_certs(RootCerts::PlatformVerifier)
                    .build(),
            )
            .build();
        Self {
            loopback: Agent::config_builder()
                .max_redirects(0)
                .max_redirects_will_error(false)
                .http_status_as_error(false)
                .user_agent(USER_AGENT)
                .max_response_header_size(MAX_HEADERS)
                .proxy(None)
                .build()
                .into(),
            anywhere: config.clone().into(),
            public_only: Agent::with_parts(
                config,
                DefaultConnector::default(),
                PublicResolver::default(),
            ),
            proxy,
            ways,
        }
    }

    fn proxy_to(&self, target: &Target) -> Result<Option<Proxy>, FetchError> {
        match (&self.proxy, target.reach) {
            (_, Reach::Loopback) => Ok(None),
            (Some(proxy), _) => Ok(Some(proxy.clone())),
            (None, _) => proxy_among(&self.ways.to(target.url.as_str())?),
        }
    }

    pub(super) fn exchange(
        &self,
        request: &FetchRequest,
        limits: Limits,
        cancelled: &dyn Fn() -> bool,
    ) -> Result<Fetched, FetchError> {
        let deadline = Instant::now() + limits.timeout;
        let mut url = Url::parse(&request.url).map_err(|_| FetchError::InvalidAddress)?;
        let mut asked_by = request.from_page.clone();
        for _ in 0..=MAX_REDIRECTS {
            if cancelled() {
                return Err(FetchError::Cancelled);
            }
            let target = Target::check(url, asked_by.as_deref())?;
            let response = self.ask(&target, request.purpose, deadline)?;
            let status = response.status();
            if let Some(next) = redirection(&target.url, &response) {
                url = next?;
                // Whoever chose the first address, this one comes from the server.
                asked_by = Some(target.url.into());
                continue;
            }
            if !status.is_success() {
                return Err(FetchError::Status(status.as_u16()));
            }
            return Ok(Fetched {
                url: target.url.into(),
                mime_type: mime_type(&response),
                bytes: read(response, limits.max_bytes, cancelled)?,
            });
        }
        Err(FetchError::TooManyRedirects)
    }

    fn ask(
        &self,
        target: &Target,
        purpose: FetchPurpose,
        deadline: Instant,
    ) -> Result<Response<Body>, FetchError> {
        let agent = match target.reach {
            Reach::Loopback => &self.loopback,
            Reach::Anywhere => &self.anywhere,
            Reach::PublicOnly => &self.public_only,
        };
        let proxy = self.proxy_to(target)?;
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(FetchError::TimedOut);
        }
        agent
            .get(target.url.as_str())
            .header(header::ACCEPT, accepted_types(purpose))
            .config()
            .proxy(proxy)
            .timeout_global(Some(left))
            .build()
            .call()
            .map_err(|error| describe(&error))
    }
}

const fn accepted_types(purpose: FetchPurpose) -> &'static str {
    match purpose {
        FetchPurpose::SearchSuggestions => "application/x-suggestions+json, application/json",
        FetchPurpose::Favicon => "image/*",
        FetchPurpose::Feed => {
            "application/atom+xml, application/rss+xml, application/xml;q=0.9, text/xml;q=0.8"
        }
        FetchPurpose::FilterList => "text/plain",
    }
}

/// The next address, when the server sends us elsewhere.
fn redirection(current: &Url, response: &Response<Body>) -> Option<Result<Url, FetchError>> {
    if !matches!(response.status().as_u16(), 301 | 302 | 303 | 307 | 308) {
        return None;
    }
    let location = response.headers().get(header::LOCATION)?;
    let next = location
        .to_str()
        .ok()
        .and_then(|location| current.join(location).ok());
    Some(next.ok_or(FetchError::InvalidAddress))
}

fn mime_type(response: &Response<Body>) -> String {
    response
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.split(';').next())
        .map(|value| value.trim().to_ascii_lowercase())
        .unwrap_or_default()
}

/// Counts the bytes once decompressed: a small file can hide a huge one.
fn read(
    response: Response<Body>,
    max_bytes: u64,
    cancelled: &dyn Fn() -> bool,
) -> Result<Vec<u8>, FetchError> {
    let mut reader = response.into_body().into_reader();
    let mut bytes = Vec::new();
    let mut chunk = vec![0; 16 * 1024];
    loop {
        if cancelled() {
            return Err(FetchError::Cancelled);
        }
        let read = match reader.read(&mut chunk) {
            Ok(0) => return Ok(bytes),
            Ok(read) => read,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(describe(&Error::from(error))),
        };
        bytes.extend_from_slice(&chunk[..read]);
        if bytes.len() as u64 > max_bytes {
            return Err(FetchError::TooLarge);
        }
    }
}

fn describe(error: &Error) -> FetchError {
    match error {
        Error::Timeout(_) => FetchError::TimedOut,
        Error::Io(error) if error.kind() == io::ErrorKind::TimedOut => FetchError::TimedOut,
        Error::Other(error) if error.is::<PrivateHost>() => FetchError::PrivateAddress,
        other => FetchError::Network(other.to_string()),
    }
}

#[derive(Debug, thiserror::Error)]
#[error("the name leads to a private network")]
struct PrivateHost;

/// Refuses names that lead to the private network. Connecting only to the addresses returned here
/// leaves no room for a name that changes its mind between the check and the connection.
#[derive(Debug, Default)]
struct PublicResolver(DefaultResolver);

impl Resolver for PublicResolver {
    fn resolve(
        &self,
        uri: &Uri,
        config: &Config,
        timeout: NextTimeout,
    ) -> Result<ResolvedSocketAddrs, Error> {
        let resolved = self.0.resolve(uri, config, timeout)?;
        // The proxy of the user is allowed to be in the private network. It then resolves names
        // by itself, from where it stands.
        if config.proxy().is_some_and(|proxy| proxy.uri() == uri) {
            return Ok(resolved);
        }
        keep_public(&resolved, self.empty())
    }
}

fn keep_public(
    resolved: &ResolvedSocketAddrs,
    mut kept: ResolvedSocketAddrs,
) -> Result<ResolvedSocketAddrs, Error> {
    for address in resolved.iter().filter(|address| is_public(address.ip())) {
        kept.push(*address);
    }
    if kept.is_empty() {
        return Err(Error::Other(Box::new(PrivateHost)));
    }
    Ok(kept)
}

#[cfg(test)]
mod tests {
    use super::super::way::testing::Desktop;
    use super::*;
    use solstice_testkit::web_server::{Gate, Response, Site, WebServer};

    const LIMITS: Limits = Limits {
        max_bytes: 1000,
        timeout: Duration::from_secs(20),
    };

    fn client() -> Client {
        Client::with(None, Box::new(Desktop::default()))
    }

    fn request(url: String) -> FetchRequest {
        FetchRequest {
            url,
            purpose: FetchPurpose::Feed,
            from_page: None,
        }
    }

    fn fetch(server: &WebServer, path: &str) -> Result<Fetched, FetchError> {
        client().exchange(&request(server.url(path)), LIMITS, &|| false)
    }

    #[test]
    fn a_file_comes_with_its_type() {
        let response = Response::bytes("Application/Atom+XML; charset=utf-8", "<feed/>").chunked();
        let server = WebServer::start(Site::new().fixed("/feed", response)).unwrap();
        let fetched = fetch(&server, "/feed").unwrap();
        assert_eq!(fetched.bytes, b"<feed/>");
        assert_eq!(fetched.mime_type, "application/atom+xml");
        assert_eq!(fetched.url, server.url("/feed"));
    }

    #[test]
    fn requests_say_nothing_about_the_user() {
        let site = Site::new().fixed("/", Response::text("").header("Set-Cookie", "id=1"));
        let server = WebServer::start(site).unwrap();
        let client = client();
        for _ in 0..2 {
            let request = request(server.url("/"));
            client.exchange(&request, LIMITS, &|| false).unwrap();
        }
        for request in server.requests() {
            assert_eq!(request.header("Cookie"), None);
            assert_eq!(request.header("Referer"), None);
            assert_eq!(request.header("Accept-Language"), None);
            assert_eq!(request.header("User-Agent"), Some(USER_AGENT));
        }
    }

    #[test]
    fn redirects_are_followed_up_to_a_point() {
        let site = Site::new()
            .fixed("/old", Response::redirect("/new?x=1"))
            .fixed("/new", Response::text("here"))
            .fixed("/loop", Response::redirect("/loop"));
        let server = WebServer::start(site).unwrap();
        assert_eq!(fetch(&server, "/old").unwrap().url, server.url("/new?x=1"));
        assert_eq!(fetch(&server, "/loop"), Err(FetchError::TooManyRedirects));
        assert_eq!(server.requests_for("/loop").len(), MAX_REDIRECTS + 1);
    }

    #[test]
    fn a_redirect_cannot_leave_the_rules() {
        let site = Site::new()
            .fixed("/clear", Response::redirect("http://example.com/"))
            .fixed("/file", Response::redirect("file:///etc/passwd"));
        let server = WebServer::start(site).unwrap();
        assert_eq!(fetch(&server, "/clear"), Err(FetchError::NotSecure));
        assert_eq!(fetch(&server, "/file"), Err(FetchError::InvalidAddress));
    }

    #[test]
    fn a_server_the_user_chose_cannot_send_us_into_the_private_network() {
        let neighbour = WebServer::start(Site::new().fixed("/", Response::text("secret"))).unwrap();
        // The same machine under a name the server of the feed does not have.
        let neighbour_url = neighbour.url_at("localhost", "/");
        let site = Site::new()
            .fixed("/neighbour", Response::redirect(&neighbour_url))
            .fixed("/router", Response::redirect("https://192.168.1.1/"));
        let server = WebServer::start(site).unwrap();
        for path in ["/neighbour", "/router"] {
            let refused = Err(FetchError::PrivateAddress);
            assert_eq!(fetch(&server, path), refused, "{path}");
        }
        assert!(neighbour.requests().is_empty());
    }

    #[test]
    fn a_login_the_user_gave_survives_a_redirect_of_the_same_server() {
        let site = Site::new()
            .fixed("/feed", Response::redirect("/feed.xml"))
            .fixed("/feed.xml", Response::text("<feed/>"));
        let server = WebServer::start(site).unwrap();
        let private = server.url("/feed").replace("//", "//ada:secret@");
        let client = Client::new();
        client
            .exchange(&request(private), LIMITS, &|| false)
            .unwrap();
        for request in server.requests() {
            let login = request.header("Authorization");
            assert_eq!(login, Some("Basic YWRhOnNlY3JldA=="), "{}", request.path);
        }
    }

    #[test]
    fn an_error_page_is_not_a_file() {
        let server = WebServer::start(Site::new()).unwrap();
        assert_eq!(fetch(&server, "/"), Err(FetchError::Status(404)));
    }

    #[test]
    fn files_larger_than_allowed_are_abandoned() {
        let site = Site::new()
            .fixed("/exact", Response::text("x".repeat(1000)))
            .fixed("/large", Response::text("x".repeat(1001)).chunked());
        let server = WebServer::start(site).unwrap();
        assert!(fetch(&server, "/exact").is_ok());
        assert_eq!(fetch(&server, "/large"), Err(FetchError::TooLarge));
    }

    #[test]
    fn a_server_that_stops_talking_is_given_up() {
        let site = Site::new().fixed("/", Response::text("abcdef").held(3, &Gate::default()));
        let server = WebServer::start(site).unwrap();
        let limits = Limits {
            timeout: Duration::from_millis(50),
            ..LIMITS
        };
        let result = client().exchange(&request(server.url("/")), limits, &|| false);
        assert_eq!(result, Err(FetchError::TimedOut));
    }

    #[test]
    fn names_that_lead_to_the_private_network_are_refused_to_pages() {
        let resolver = PublicResolver::default();
        let addresses = |texts: &[&str]| {
            let mut addresses = resolver.empty();
            for text in texts {
                addresses.push(text.parse().unwrap());
            }
            addresses
        };
        let mixed = addresses(&["10.0.0.1:443", "1.1.1.1:443"]);
        let kept = keep_public(&mixed, resolver.empty()).unwrap();
        assert_eq!(kept.iter().count(), 1);

        let private = addresses(&["127.0.0.1:443", "[::1]:443"]);
        let refused = keep_public(&private, resolver.empty()).unwrap_err();
        assert_eq!(describe(&refused), FetchError::PrivateAddress);
    }
}
