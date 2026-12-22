//! A web server for one test process. Checks publish the pages they need and read what was asked.

use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::sync::mpsc::Receiver;
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;

const CERTIFICATE: &[u8] = include_bytes!("fixtures/self-signed.der");
const KEY: &[u8] = include_bytes!("fixtures/self-signed-key.der");

#[derive(Clone, Debug, Default)]
pub(crate) struct Request {
    pub(crate) path: String,
    pub(crate) query: String,
    pub(crate) headers: HashMap<String, String>,
    pub(crate) body: String,
}

impl Request {
    pub(crate) fn header(&self, name: &str) -> Option<&str> {
        self.headers.get(name).map(String::as_str)
    }
}

pub(crate) struct Response {
    status: &'static str,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
    /// Each part of the body but the first waits for this.
    gate: Option<Mutex<Receiver<()>>>,
    parts: usize,
    /// Announces the whole body and only sends half of it.
    cut_short: bool,
    /// Without these credentials the answer is a refusal.
    credentials: Option<&'static str>,
}

impl Response {
    pub(crate) fn html(body: &str) -> Self {
        Self::of("text/html; charset=utf-8", body)
    }

    pub(crate) fn of(mime_type: &str, body: impl AsRef<[u8]>) -> Self {
        Self {
            status: "200 OK",
            headers: vec![("Content-Type".into(), mime_type.into())],
            body: body.as_ref().to_vec(),
            gate: None,
            parts: 1,
            cut_short: false,
            credentials: None,
        }
    }

    pub(crate) fn redirect(to: &str) -> Self {
        Self {
            status: "302 Found",
            ..Self::html("").with("Location", to)
        }
    }

    pub(crate) fn with(mut self, name: &str, value: &str) -> Self {
        self.headers.push((name.into(), value.into()));
        self
    }

    pub(crate) fn status(mut self, status: &'static str) -> Self {
        self.status = status;
        self
    }

    pub(crate) fn half_until(self, gate: Receiver<()>) -> Self {
        self.in_parts(2, gate)
    }

    pub(crate) fn in_parts(mut self, parts: usize, gate: Receiver<()>) -> Self {
        self.gate = Some(Mutex::new(gate));
        self.parts = parts;
        self
    }

    pub(crate) fn cut_short(mut self) -> Self {
        self.cut_short = true;
        self
    }

    /// `credentials` is `name:password` in base 64.
    pub(crate) fn behind(mut self, credentials: &'static str) -> Self {
        self.credentials = Some(credentials);
        self
    }
}

#[derive(Default)]
struct Site {
    pages: Mutex<HashMap<String, Arc<Response>>>,
    requests: Mutex<Vec<Request>>,
}

/// The same pages, over HTTP and over HTTPS with a certificate nobody trusts.
#[derive(Clone)]
pub(crate) struct Server {
    site: Arc<Site>,
    port: u16,
    encrypted_port: u16,
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Server {
    pub(crate) fn start() -> std::io::Result<Self> {
        let site = Arc::new(Site::default());
        let plain = TcpListener::bind("127.0.0.1:0")?;
        let encrypted = TcpListener::bind("127.0.0.1:0")?;
        let server = Self {
            site: Arc::clone(&site),
            port: plain.local_addr()?.port(),
            encrypted_port: encrypted.local_addr()?.port(),
        };
        let tls = Arc::new(tls()?);
        let pages = Arc::clone(&site);
        accept(plain, move |stream| {
            let _ = answer(&pages, &mut BufReader::new(&stream));
            let _ = stream.shutdown(Shutdown::Write);
        });
        accept(encrypted, move |stream| {
            let Ok(connection) = rustls::ServerConnection::new(Arc::clone(&tls)) else {
                return;
            };
            let mut stream = rustls::StreamOwned::new(connection, stream);
            let _ = answer(&site, &mut BufReader::new(&mut stream));
            stream.conn.send_close_notify();
            let _ = stream.flush();
        });
        Ok(server)
    }

    pub(crate) fn publish(&self, path: &str, response: Response) -> String {
        lock(&self.site.pages).insert(path.into(), Arc::new(response));
        self.address("127.0.0.1", path)
    }

    pub(crate) fn page(&self, path: &str, html: &str) -> String {
        self.publish(path, Response::html(html))
    }

    /// The same page under another name of this machine. Different names are different sites.
    pub(crate) fn address(&self, host: &str, path: &str) -> String {
        format!("http://{host}:{}{path}", self.port)
    }

    pub(crate) fn encrypted_address(&self, path: &str) -> String {
        format!("https://127.0.0.1:{}{path}", self.encrypted_port)
    }

    pub(crate) fn origin(&self) -> String {
        self.address("127.0.0.1", "")
    }

    /// Requests received for `path` so far.
    pub(crate) fn requests(&self, path: &str) -> Vec<Request> {
        lock(&self.site.requests)
            .iter()
            .filter(|request| request.path == path)
            .cloned()
            .collect()
    }

    /// Forgets the requests made so far for `path` with this query.
    pub(crate) fn forget_requests(&self, path: &str, query: &str) {
        let is_other = |request: &Request| request.path != path || request.query != query;
        lock(&self.site.requests).retain(is_other);
    }
}

fn accept(listener: TcpListener, serve: impl Fn(TcpStream) + Clone + Send + 'static) {
    thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let serve = serve.clone();
            thread::spawn(move || serve(stream));
        }
    });
}

#[expect(
    deprecated,
    reason = "fast to build, and it only talks to the browser under test"
)]
fn tls() -> std::io::Result<rustls::ServerConfig> {
    let key = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(KEY));
    rustls::ServerConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
        .with_safe_default_protocol_versions()
        .map_err(std::io::Error::other)?
        .with_no_client_auth()
        .with_single_cert(vec![CertificateDer::from(CERTIFICATE)], key)
        .map_err(std::io::Error::other)
}

const NOT_FOUND: &[u8] =
    b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
const UNAUTHORIZED: &[u8] = b"HTTP/1.1 401 Unauthorized\r\n\
    WWW-Authenticate: Basic realm=\"Vault\"\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";

fn answer<S: Read>(site: &Site, stream: &mut BufReader<S>) -> std::io::Result<()>
where
    BufReader<S>: WriteThrough,
{
    let request = read(stream)?;
    let response = lock(&site.pages).get(&request.path).cloned();
    let authorization = request.header("authorization").map(str::to_owned);
    lock(&site.requests).push(request);
    let Some(response) = response else {
        return stream.write_through(NOT_FOUND);
    };
    let wanted = response
        .credentials
        .map(|credentials| format!("Basic {credentials}"));
    if wanted.is_some() && authorization != wanted {
        return stream.write_through(UNAUTHORIZED);
    }
    let mut head = format!(
        "HTTP/1.1 {}\r\nContent-Length: {}\r\nConnection: close\r\n",
        response.status,
        response.body.len()
    );
    for (name, value) in &response.headers {
        head.extend([name, ": ", value, "\r\n"]);
    }
    stream.write_through(format!("{head}\r\n").as_bytes())?;
    if response.cut_short {
        return stream.write_through(&response.body[..response.body.len() / 2]);
    }
    let size = response.body.len().div_ceil(response.parts).max(1);
    for (index, part) in response.body.chunks(size).enumerate() {
        if let Some(gate) = response.gate.as_ref().filter(|_| index > 0) {
            // The gate also opens when the check is over and drops its end.
            let _ = lock(gate).recv();
        }
        stream.write_through(part)?;
    }
    Ok(())
}

/// Writes to the stream behind a buffered reader.
trait WriteThrough {
    fn write_through(&mut self, bytes: &[u8]) -> std::io::Result<()>;
}

impl WriteThrough for BufReader<&TcpStream> {
    fn write_through(&mut self, bytes: &[u8]) -> std::io::Result<()> {
        self.get_mut().write_all(bytes)?;
        self.get_mut().flush()
    }
}

type Encrypted = rustls::StreamOwned<rustls::ServerConnection, TcpStream>;

impl WriteThrough for BufReader<&mut Encrypted> {
    fn write_through(&mut self, bytes: &[u8]) -> std::io::Result<()> {
        self.get_mut().write_all(bytes)?;
        self.get_mut().flush()
    }
}

fn read(stream: &mut impl BufRead) -> std::io::Result<Request> {
    let mut line = String::new();
    stream.read_line(&mut line)?;
    let target = line
        .split_whitespace()
        .nth(1)
        .unwrap_or_default()
        .to_owned();
    let (path, query) = target.split_once('?').unwrap_or((&target, ""));
    let mut request = Request {
        path: path.into(),
        query: query.into(),
        ..Request::default()
    };
    loop {
        line.clear();
        stream.read_line(&mut line)?;
        let Some((name, value)) = line.trim_end().split_once(':') else {
            break;
        };
        request
            .headers
            .insert(name.to_ascii_lowercase(), value.trim().to_owned());
    }
    let length = request
        .header("content-length")
        .and_then(|length| length.parse().ok());
    let mut body = vec![0; length.unwrap_or(0)];
    stream.read_exact(&mut body)?;
    request.body = String::from_utf8_lossy(&body).into_owned();
    Ok(request)
}
