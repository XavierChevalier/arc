//! Addresses made for reading.
//!
//! What is shown must never mislead: user names are left out (`https://bank.com@evil.com`),
//! invisible and direction-changing characters stay encoded, and so do suspicious host names.

use super::homograph::is_safe_to_show;
use super::host::without_www;
use std::borrow::Cow;
use std::fmt::Write as _;
use url::{Url, quirks};

/// The host for labels and rows: no `www.`, in its own script when that is safe.
pub fn display_host(host: &str) -> String {
    unicode_host(without_www(host)).into_owned()
}

/// The address without scheme and user name, with a readable path. Files show their path.
///
/// Typing it again leads to the same page.
pub fn display_address(url: &str) -> String {
    if plain_web_address(url).is_none() && Url::parse(url).is_err() {
        return url.to_owned();
    }
    readable(url).into_owned()
}

/// Like [`display_address`], scheme included: the text to put in the command bar to edit an
/// address.
pub fn address_for_editing(url: &str) -> String {
    match Url::parse(url) {
        Ok(parsed) if matches!(parsed.scheme(), "http" | "https") => {
            format!("{}://{}", parsed.scheme(), display_address(url))
        }
        _ => display_address(url),
    }
}

/// The shortest honest form, for matching and for rows: no scheme, no `www.`.
pub fn brief_address(url: &str) -> Cow<'_, str> {
    match readable(url) {
        Cow::Borrowed(address) => Cow::Borrowed(strip_leading_www(address)),
        Cow::Owned(address) => Cow::Owned(strip_leading_www(&address).to_owned()),
    }
}

fn strip_leading_www(address: &str) -> &str {
    let end = address.find(['/', '?', '#', ':']).unwrap_or(address.len());
    &address[end - without_www(&address[..end]).len()..]
}

fn readable(url: &str) -> Cow<'_, str> {
    if let Some(address) = plain_web_address(url) {
        return Cow::Borrowed(address);
    }
    match Url::parse(url) {
        Ok(parsed) => Cow::Owned(render(&parsed)),
        Err(_) => Cow::Borrowed(url),
    }
}

/// Nearly every address of a history is already readable: a slice of it will do, no parsing.
fn plain_web_address(url: &str) -> Option<&str> {
    let address = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))?;
    let (host, rest) = address.split_at(address.find('/')?);
    let is_plain_host = !host.is_empty()
        && host
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'.' | b'-'))
        && !host.split('.').any(is_encoded);
    let is_plain_rest = rest.bytes().all(|b| b.is_ascii_graphic() && b != b'%');
    (is_plain_host && is_plain_rest).then_some(if rest == "/" { host } else { address })
}

fn render(url: &Url) -> String {
    if url.cannot_be_a_base() {
        return readable_escapes(url.as_str());
    }
    let is_web = matches!(url.scheme(), "http" | "https");
    let mut text = String::new();
    if !is_web && url.scheme() != "file" {
        let _ = write!(text, "{}://", url.scheme());
    }
    if let Some(host) = url.host_str() {
        text.push_str(&unicode_host(host));
    }
    if let Some(port) = url.port() {
        let _ = write!(text, ":{port}");
    }
    let bare = url.path() == "/" && url.query().is_none() && url.fragment().is_none();
    if !(is_web && bare) {
        text.push_str(&readable_escapes(url.path()));
    }
    if let Some(query) = url.query() {
        text.push('?');
        text.push_str(&readable_escapes(query));
    }
    if let Some(fragment) = url.fragment() {
        text.push('#');
        text.push_str(&readable_escapes(fragment));
    }
    text
}

fn unicode_host(host: &str) -> Cow<'_, str> {
    if !host.split('.').any(is_encoded) {
        return Cow::Borrowed(host);
    }
    let decoded: Vec<String> = host.split('.').map(decoded_label).collect();
    let top = decoded.last().map_or("", String::as_str);
    let labels: Vec<&str> = host
        .split('.')
        .zip(&decoded)
        .map(|(raw, shown)| {
            if is_safe_to_show(shown, top) {
                shown.as_str()
            } else {
                raw
            }
        })
        .collect();
    Cow::Owned(labels.join("."))
}

fn is_encoded(label: &str) -> bool {
    label
        .get(..4)
        .is_some_and(|start| start.eq_ignore_ascii_case("xn--"))
}

fn decoded_label(label: &str) -> String {
    if !is_encoded(label) {
        return label.to_owned();
    }
    let decoded = quirks::domain_to_unicode(label);
    if decoded.is_empty() || decoded.contains('\u{fffd}') {
        label.to_owned()
    } else {
        decoded
    }
}

/// Decodes `%C3%A9` to `é`, and leaves encoded whatever would be ambiguous, invisible or would
/// change the meaning of the address.
fn readable_escapes(text: &str) -> String {
    let mut shown = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find('%') {
        shown.push_str(&rest[..start]);
        let run = escape_run(&rest[start..]);
        if run.is_empty() {
            shown.push('%');
            rest = &rest[start + 1..];
        } else {
            rest = &rest[start + run.len() * 3..];
            push_decoded(&mut shown, &run);
        }
    }
    shown.push_str(rest);
    shown
}

/// The bytes of the `%XX` sequences at the start of `text`.
fn escape_run(text: &str) -> Vec<u8> {
    text.as_bytes()
        .as_chunks::<3>()
        .0
        .iter()
        .map_while(|chunk| {
            let digit = |byte: u8| char::from(byte).to_digit(16);
            let value = (chunk[0] == b'%').then(|| Some(digit(chunk[1])? * 16 + digit(chunk[2])?));
            value.flatten().and_then(|value| u8::try_from(value).ok())
        })
        .collect()
}

fn push_decoded(shown: &mut String, run: &[u8]) {
    for chunk in run.utf8_chunks() {
        for c in chunk.valid().chars() {
            if is_readable(c) {
                shown.push(c);
            } else {
                push_escaped(shown, c.encode_utf8(&mut [0; 4]).as_bytes());
            }
        }
        push_escaped(shown, chunk.invalid());
    }
}

fn push_escaped(shown: &mut String, bytes: &[u8]) {
    for byte in bytes {
        let _ = write!(shown, "%{byte:02X}");
    }
}

fn is_readable(c: char) -> bool {
    if c.is_ascii() {
        // Delimiters keep their escape: `%2F` is not `/`. So do letters and digits, which could
        // complete a lone `%` before them into an escape that was not there.
        return matches!(c, '-' | '.' | '_' | '~');
    }
    let invisible = matches!(
        u32::from(c),
        0x00ad
            | 0x034f
            | 0x061c
            | 0x115f..=0x1160
            | 0x17b4..=0x17b5
            | 0x180b..=0x180f
            | 0x200b..=0x200f
            | 0x202a..=0x202e
            | 0x2060..=0x206f
            | 0x2800
            | 0x3164
            | 0xe000..=0xf8ff
            | 0xfe00..=0xfe0f
            | 0xfeff
            | 0xffa0
            | 0xfff0..=0xffff
            | 0xe0000..=0x10_ffff
    );
    !invisible && !c.is_whitespace() && !c.is_control()
}

#[cfg(test)]
#[path = "display_tests.rs"]
mod tests;
