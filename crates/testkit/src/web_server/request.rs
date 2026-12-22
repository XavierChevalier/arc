//! What a client asked.

use std::io::{self, BufRead, BufReader, Read};
use std::net::TcpStream;

/// Enough for tests; keeps a broken client from filling the memory.
const MAX_HEAD: u64 = 64 * 1024;
const MAX_BODY: usize = 16 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Request {
    pub method: String,
    /// Without the query, still percent-encoded.
    pub path: String,
    /// What follows the question mark, still percent-encoded.
    pub query: String,
    /// In the order they came.
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Request {
    /// The value of a header, whatever the case of its name.
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }

    /// `None` when the client closed the connection without asking anything.
    pub(super) fn read(stream: &TcpStream) -> io::Result<Option<Self>> {
        let mut head = BufReader::new(stream).take(MAX_HEAD);
        let first = line(&mut head)?;
        let mut parts = first.split(' ');
        let (Some(method), Some(target)) = (parts.next(), parts.next()) else {
            return Ok(None);
        };
        let (path, query) = target.split_once('?').unwrap_or((target, ""));
        let mut request = Self {
            method: method.into(),
            path: path.into(),
            query: query.into(),
            headers: Vec::new(),
            body: Vec::new(),
        };
        loop {
            let line = line(&mut head)?;
            let Some((name, value)) = line.split_once(':') else {
                break;
            };
            request.headers.push((name.into(), value.trim().into()));
        }
        let length = request
            .header("Content-Length")
            .and_then(|length| length.parse().ok())
            .unwrap_or(0_usize);
        request.body = vec![0; length.min(MAX_BODY)];
        head.into_inner().read_exact(&mut request.body)?;
        Ok(Some(request))
    }
}

fn line(input: &mut impl BufRead) -> io::Result<String> {
    let mut line = String::new();
    input.read_line(&mut line)?;
    line.truncate(line.trim_end().len());
    Ok(line)
}
