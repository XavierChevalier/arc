//! A small web server for integration tests: no dependency, no fixed port, no real network.
//!
//! ```
//! use solstice_testkit::web_server::{Response, Site, WebServer};
//!
//! let site = Site::new()
//!     .page("/", "<title>Home</title>")
//!     .route("/hello", |request| Response::text(format!("hello {}", request.query)));
//! let server = WebServer::start(site)?;
//! assert!(server.url("/hello?you").starts_with("http://127.0.0.1:"));
//! # Ok::<(), std::io::Error>(())
//! ```

mod request;
mod response;

pub use request::Request;
pub use response::{Gate, Response};

use std::io::{self, BufWriter};
use std::net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::{self, JoinHandle};

type Handler = Box<dyn Fn(&Request) -> Response + Send + Sync>;

struct Protection {
    prefix: String,
    realm: String,
    /// The value of the `Authorization` header that opens it.
    expected: String,
}

/// What a server shows. Unknown paths answer 404.
#[derive(Default)]
pub struct Site {
    routes: Vec<(String, Handler)>,
    protections: Vec<Protection>,
}

impl std::fmt::Debug for Site {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_list()
            .entries(self.routes.iter().map(|(path, _)| path))
            .finish()
    }
}

impl Site {
    pub fn new() -> Self {
        Self::default()
    }

    /// An HTML page that never changes.
    #[must_use]
    pub fn page(self, path: &str, html: impl Into<String>) -> Self {
        self.fixed(path, Response::html(html))
    }

    #[must_use]
    pub fn fixed(self, path: &str, response: Response) -> Self {
        self.route(path, move |_| response.clone())
    }

    /// `path` is matched exactly, without the query. The last route added wins.
    #[must_use]
    pub fn route(
        mut self,
        path: &str,
        handler: impl Fn(&Request) -> Response + Send + Sync + 'static,
    ) -> Self {
        self.routes.push((path.into(), Box::new(handler)));
        self
    }

    /// Asks for a name and a password below `prefix`.
    #[must_use]
    pub fn protected(mut self, prefix: &str, realm: &str, user: &str, password: &str) -> Self {
        self.protections.push(Protection {
            prefix: prefix.into(),
            realm: realm.into(),
            expected: format!("Basic {}", base64(format!("{user}:{password}").as_bytes())),
        });
        self
    }

    fn answer(&self, request: &Request) -> Response {
        let refused = self.protections.iter().find(|protection| {
            request.path.starts_with(&protection.prefix)
                && request.header("Authorization") != Some(&protection.expected)
        });
        if let Some(Protection { realm, .. }) = refused {
            return Response::text("Who are you?")
                .status(401)
                .header("WWW-Authenticate", format!("Basic realm=\"{realm}\""));
        }
        self.routes
            .iter()
            .rfind(|(path, _)| *path == request.path)
            .map_or_else(
                || Response::text("Nothing here").status(404),
                |(_, handler)| handler(request),
            )
    }
}

#[derive(Debug)]
struct Shared {
    site: Site,
    log: Mutex<Vec<Request>>,
    /// Gates of the responses under way, opened at the end so that no thread stays behind.
    gates: Mutex<Vec<Gate>>,
    stopped: AtomicBool,
}

/// Serves a [`Site`] on this machine only, until dropped.
#[derive(Debug)]
pub struct WebServer {
    address: SocketAddr,
    shared: Arc<Shared>,
    listener: Option<JoinHandle<()>>,
}

impl WebServer {
    /// Listens on a free port chosen by the system.
    pub fn start(site: Site) -> io::Result<Self> {
        Self::start_at(0, site)
    }

    /// Listens on the port of a server that stopped, for clients that remember its address.
    pub fn start_at(port: u16, site: Site) -> io::Result<Self> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, port))?;
        let address = listener.local_addr()?;
        let shared = Arc::new(Shared {
            site,
            log: Mutex::default(),
            gates: Mutex::default(),
            stopped: AtomicBool::new(false),
        });
        let accepting = Arc::clone(&shared);
        let listener = thread::Builder::new()
            .name("test-web-server".into())
            .spawn(move || accept(&listener, &accepting))?;
        Ok(Self {
            address,
            shared,
            listener: Some(listener),
        })
    }

    /// The full address of `path`, which starts with a slash.
    pub fn url(&self, path: &str) -> String {
        format!("http://{}{path}", self.address)
    }

    /// The same page under another name of this machine, such as `other.localhost`: another site
    /// in the eyes of a browser.
    pub fn url_at(&self, host: &str, path: &str) -> String {
        format!("http://{host}:{}{path}", self.address.port())
    }

    pub fn address(&self) -> SocketAddr {
        self.address
    }

    /// Everything asked so far.
    pub fn requests(&self) -> Vec<Request> {
        lock(&self.shared.log).clone()
    }

    /// The requests for one path.
    pub fn requests_for(&self, path: &str) -> Vec<Request> {
        let mut requests = self.requests();
        requests.retain(|request| request.path == path);
        requests
    }
}

impl Drop for WebServer {
    fn drop(&mut self) {
        self.shared.stopped.store(true, Ordering::SeqCst);
        lock(&self.shared.gates).iter().for_each(Gate::open);
        // The thread waits for a connection: give it one to let it see that it must stop.
        let woken = TcpStream::connect(self.address).is_ok();
        if let Some(listener) = self.listener.take().filter(|_| woken) {
            // A panic there was already printed.
            let _ = listener.join();
        }
    }
}

fn accept(listener: &TcpListener, shared: &Arc<Shared>) {
    for stream in listener.incoming() {
        if shared.stopped.load(Ordering::SeqCst) {
            break;
        }
        let Ok(stream) = stream else { continue };
        let shared = Arc::clone(shared);
        // A thread per connection: browsers open several and leave some idle. Errors are clients
        // that went away.
        thread::spawn(move || serve(&stream, &shared));
    }
}

fn serve(stream: &TcpStream, shared: &Shared) -> io::Result<()> {
    let Some(request) = Request::read(stream)? else {
        return Ok(());
    };
    let response = shared.site.answer(&request);
    lock(&shared.log).push(request.clone());
    if let Some((_, gate)) = &response.held {
        lock(&shared.gates).push(gate.clone());
        // Too late for the server to do it.
        if shared.stopped.load(Ordering::SeqCst) {
            gate.open();
        }
    }
    response.send(&request, &mut BufWriter::new(stream))
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn base64(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut text = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for group in bytes.chunks(3) {
        let bits = group
            .iter()
            .chain([&0, &0])
            .take(3)
            .fold(0_usize, |bits, byte| bits << 8 | usize::from(*byte));
        for digit in 0..4 {
            text.push(if digit <= group.len() {
                char::from(DIGITS[bits >> (18 - 6 * digit) & 63])
            } else {
                '='
            });
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};

    fn exchange(server: &WebServer, request: &str) -> String {
        let mut stream = TcpStream::connect(server.address()).unwrap();
        stream.write_all(request.as_bytes()).unwrap();
        let mut answer = String::new();
        stream.read_to_string(&mut answer).unwrap();
        answer
    }

    fn get(server: &WebServer, path: &str, headers: &str) -> String {
        exchange(server, &format!("GET {path} HTTP/1.1\r\n{headers}\r\n"))
    }

    fn serving(path: &str, response: Response) -> WebServer {
        WebServer::start(Site::new().fixed(path, response)).unwrap()
    }

    #[test]
    fn pages_are_served_and_requests_logged() {
        let server = WebServer::start(Site::new().page("/a", "<p>hi")).unwrap();
        let answer = get(&server, "/a?q=1", "Accept: */*\r\n");
        assert!(answer.starts_with("HTTP/1.1 200 OK\r\n"));
        assert!(answer.contains("Content-Type: text/html"));
        assert!(answer.ends_with("\r\n\r\n<p>hi"));
        let requests = server.requests_for("/a");
        assert_eq!(requests[0].query, "q=1");
        assert_eq!(requests[0].header("accept"), Some("*/*"));
    }

    #[test]
    fn unknown_paths_are_not_found() {
        let server = WebServer::start(Site::new()).unwrap();
        assert!(get(&server, "/", "").starts_with("HTTP/1.1 404 "));
    }

    #[test]
    fn closures_see_what_was_sent() {
        let site = Site::new().route("/echo", |request| {
            Response::bytes("text/plain", request.body.clone())
        });
        let server = WebServer::start(site).unwrap();
        let request = "POST /echo HTTP/1.1\r\ncontent-length: 5\r\n\r\nhello";
        assert!(exchange(&server, request).ends_with("\r\n\r\nhello"));
    }

    #[test]
    fn protected_pages_want_the_right_password() {
        let site = Site::new()
            .page("/private/a", "secret")
            .protected("/private", "Vault", "ada", "pass");
        let server = WebServer::start(site).unwrap();
        let refused = get(&server, "/private/a", "");
        assert!(refused.contains("WWW-Authenticate: Basic realm=\"Vault\""));
        // "ada:pass"
        let accepted = get(
            &server,
            "/private/a",
            "Authorization: Basic YWRhOnBhc3M=\r\n",
        );
        assert!(accepted.ends_with("secret"));
    }

    #[test]
    fn chunked_bodies_do_not_announce_their_length() {
        let response = Response::text("abcdef")
            .chunked()
            .paced(4, std::time::Duration::ZERO);
        let answer = get(&serving("/", response), "/", "");
        assert!(!answer.contains("Content-Length"));
        assert!(answer.ends_with("4\r\nabcd\r\n2\r\nef\r\n0\r\n\r\n"));
    }

    #[test]
    fn an_interrupted_download_can_be_resumed() {
        let response = Response::bytes("application/zip", "0123456789")
            .download("a.zip")
            .resumable();
        let answer = get(&serving("/", response), "/", "Range: bytes=7-\r\n");
        assert!(answer.starts_with("HTTP/1.1 206 "));
        assert!(answer.contains("Content-Range: bytes 7-9/10"));
        assert!(answer.contains("attachment; filename=\"a.zip\""));
        assert!(answer.ends_with("\r\n\r\n789"));
    }

    #[test]
    fn a_held_response_continues_when_the_gate_opens() {
        let gate = Gate::default();
        let server = serving("/", Response::text("abcdef").held(3, &gate));
        let mut stream = TcpStream::connect(server.address()).unwrap();
        stream.write_all(b"GET / HTTP/1.1\r\n\r\n").unwrap();
        let mut received = Vec::new();
        while !received.ends_with(b"abc") {
            let mut byte = [0];
            stream.read_exact(&mut byte).unwrap();
            received.extend(byte);
        }
        gate.open();
        let mut rest = String::new();
        stream.read_to_string(&mut rest).unwrap();
        assert_eq!(rest, "def");
    }

    #[test]
    fn stopping_releases_the_responses_still_held() {
        let server = serving("/", Response::text("abc").held(0, &Gate::default()));
        let mut stream = TcpStream::connect(server.address()).unwrap();
        stream.write_all(b"GET / HTTP/1.1\r\n\r\n").unwrap();
        drop(server);
        let mut answer = String::new();
        // Either answered, or closed before the request was read; never stuck.
        let _ = stream.read_to_string(&mut answer);
    }

    #[test]
    fn redirects_name_their_target() {
        let server = serving("/", Response::redirect("/next"));
        let answer = get(&server, "/", "");
        assert!(answer.starts_with("HTTP/1.1 302 Found\r\nLocation: /next\r\n"));
    }

    #[test]
    fn encoding_pads_to_groups_of_four() {
        for (clear, encoded) in [("", ""), ("a", "YQ=="), ("ab", "YWI="), ("abc", "YWJj")] {
            assert_eq!(base64(clear.as_bytes()), encoded);
        }
    }
}
