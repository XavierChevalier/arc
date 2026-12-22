//! What the server answers, and how badly it behaves while doing so.

use super::Request;
use std::io::{self, Write};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

/// Keeps responses waiting until the test decides otherwise. Clones are the same gate.
///
/// Slow servers can thus be tested without depending on time.
#[derive(Clone, Debug, Default)]
pub struct Gate(Arc<(Mutex<bool>, Condvar)>);

impl Gate {
    pub fn open(&self) {
        *self.0.0.lock().unwrap_or_else(PoisonError::into_inner) = true;
        self.0.1.notify_all();
    }

    pub(super) fn wait(&self) {
        let mut open = self.0.0.lock().unwrap_or_else(PoisonError::into_inner);
        while !*open {
            open = self.0.1.wait(open).unwrap_or_else(PoisonError::into_inner);
        }
    }
}

#[derive(Clone, Debug)]
pub struct Response {
    status: u16,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
    /// Bytes sent at a time, and the wait between them.
    pace: Option<(usize, Duration)>,
    chunked: bool,
    resumable: bool,
    /// Bytes of the body sent before waiting for the gate.
    pub(super) held: Option<(usize, Gate)>,
}

impl Response {
    pub fn new(status: u16) -> Self {
        Self {
            status,
            headers: Vec::new(),
            body: Vec::new(),
            pace: None,
            chunked: false,
            resumable: false,
            held: None,
        }
    }

    pub fn html(body: impl Into<String>) -> Self {
        Self::bytes("text/html; charset=utf-8", body.into())
    }

    pub fn text(body: impl Into<String>) -> Self {
        Self::bytes("text/plain; charset=utf-8", body.into())
    }

    pub fn bytes(mime_type: &str, body: impl Into<Vec<u8>>) -> Self {
        let mut response = Self::new(200).header("Content-Type", mime_type);
        response.body = body.into();
        response
    }

    pub fn redirect(to: impl Into<String>) -> Self {
        Self::new(302).header("Location", to)
    }

    #[must_use]
    pub fn status(mut self, status: u16) -> Self {
        self.status = status;
        self
    }

    /// Added to those already there, even with the same name.
    #[must_use]
    pub fn header(mut self, name: &str, value: impl Into<String>) -> Self {
        self.headers.push((name.into(), value.into()));
        self
    }

    /// To be saved as a file instead of shown.
    #[must_use]
    pub fn download(self, file_name: &str) -> Self {
        let value = format!("attachment; filename=\"{file_name}\"");
        self.header("Content-Disposition", value)
    }

    /// Does not announce the length of the body.
    #[must_use]
    pub fn chunked(mut self) -> Self {
        self.chunked = true;
        self
    }

    /// Answers requests for the rest of an interrupted download.
    #[must_use]
    pub fn resumable(mut self) -> Self {
        self.resumable = true;
        self.header("Accept-Ranges", "bytes")
    }

    /// Sends `size` bytes at a time with a wait in between.
    #[must_use]
    pub fn paced(mut self, size: usize, wait: Duration) -> Self {
        self.pace = Some((size.max(1), wait));
        self
    }

    /// Sends the headers and `sent` bytes of the body, then waits for the gate. With `sent` at
    /// zero nothing is sent before, not even the headers.
    #[must_use]
    pub fn held(mut self, sent: usize, gate: &Gate) -> Self {
        self.held = Some((sent, gate.clone()));
        self
    }

    pub(super) fn send(mut self, request: &Request, output: &mut impl Write) -> io::Result<()> {
        if self.resumable {
            self.keep_requested_range(request);
        }
        if let Some((0, gate)) = self.held.take_if(|(sent, _)| *sent == 0) {
            gate.wait();
        }
        self.send_head(output)?;
        if request.method == "HEAD" {
            return Ok(());
        }
        let (before, after) = match &self.held {
            Some((sent, _)) => self.body.split_at((*sent).min(self.body.len())),
            None => (&self.body[..], &[][..]),
        };
        self.send_body(before, output)?;
        if let Some((_, gate)) = &self.held {
            gate.wait();
        }
        self.send_body(after, output)?;
        if self.chunked {
            output.write_all(b"0\r\n\r\n")?;
        }
        output.flush()
    }

    fn send_head(&self, output: &mut impl Write) -> io::Result<()> {
        let mut head = format!("HTTP/1.1 {} {}\r\n", self.status, reason(self.status));
        let length = if self.chunked {
            ("Transfer-Encoding".into(), "chunked".into())
        } else {
            ("Content-Length".into(), self.body.len().to_string())
        };
        let close = ("Connection".into(), "close".into());
        for (name, value) in self.headers.iter().chain([&length, &close]) {
            head.extend([name, ": ", value, "\r\n"]);
        }
        head.push_str("\r\n");
        output.write_all(head.as_bytes())?;
        output.flush()
    }

    fn send_body(&self, body: &[u8], output: &mut impl Write) -> io::Result<()> {
        let (size, wait) = self.pace.unwrap_or((usize::MAX, Duration::ZERO));
        for piece in body.chunks(size) {
            if self.chunked {
                write!(output, "{:x}\r\n", piece.len())?;
                output.write_all(piece)?;
                output.write_all(b"\r\n")?;
            } else {
                output.write_all(piece)?;
            }
            output.flush()?;
            thread::sleep(wait);
        }
        Ok(())
    }

    /// Understands `Range: bytes=<start>-`, the form used to resume downloads.
    fn keep_requested_range(&mut self, request: &Request) {
        let start = request
            .header("Range")
            .and_then(|range| range.strip_prefix("bytes=")?.strip_suffix('-'))
            .and_then(|start| start.parse::<usize>().ok())
            .filter(|start| *start < self.body.len());
        if let Some(start) = start {
            let total = self.body.len();
            self.body.drain(..start);
            self.status = 206;
            let range = format!("bytes {start}-{}/{total}", total - 1);
            self.headers.push(("Content-Range".into(), range));
        }
    }
}

const fn reason(status: u16) -> &'static str {
    match status {
        200 => "OK",
        204 => "No Content",
        206 => "Partial Content",
        301 => "Moved Permanently",
        302 => "Found",
        303 => "See Other",
        304 => "Not Modified",
        307 => "Temporary Redirect",
        308 => "Permanent Redirect",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        500 => "Internal Server Error",
        503 => "Service Unavailable",
        _ => "Other",
    }
}
