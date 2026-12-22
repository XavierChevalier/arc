//! Is this an address or a search?
//!
//! Addresses are recognised by an allow list: whatever is not clearly one is a search, so a
//! pasted `javascript:` or `data:` address can never run.

use super::host::is_local_host;
use super::known_names::{LOCAL_ENDINGS, is_country, is_file_ending};
use super::schemes::{INTERNAL_SCHEME, is_external, is_refused};
use std::net::Ipv4Addr;
use url::Url;

/// Below this a number after a name is more often a verse or a score than a port.
const LOWEST_PORT_OF_BARE_NAME: u16 = 80;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TypingContext<'a> {
    /// Assume `https` when the user did not write a scheme.
    pub https_first: bool,
    /// The home directory, to understand `~/notes.html`.
    pub home: Option<&'a str>,
}

impl Default for TypingContext<'_> {
    fn default() -> Self {
        Self {
            https_first: true,
            home: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TypedInput {
    /// To load in a page.
    Address(String),
    /// A local file, as a `file:` address, to load in a page.
    File(String),
    /// Belongs to another application: `mailto:`, `tel:`, `someapp://`.
    External(String),
    /// A page of the browser itself. It may not exist.
    Internal(String),
    /// Words to look for, with spaces tidied. Empty when nothing was typed.
    Search(String),
}

/// Tells what the user meant by the text typed or pasted in the command bar.
pub fn classify(typed: &str, context: TypingContext<'_>) -> TypedInput {
    let text =
        typed.trim_matches(|c: char| c.is_whitespace() || matches!(c, '\u{feff}' | '\u{200b}'));
    joined_lines(text)
        .and_then(|line| address(&line, context))
        .unwrap_or_else(|| {
            TypedInput::Search(text.split_whitespace().collect::<Vec<_>>().join(" "))
        })
}

/// A long address copied from a mail may be cut in lines; several paragraphs are not an address.
fn joined_lines(text: &str) -> Option<String> {
    let mut lines = text.lines().map(str::trim);
    let mut joined = lines.next()?.to_owned();
    for line in lines {
        if line.contains(char::is_whitespace) || line.contains("://") {
            return None;
        }
        joined.push_str(line);
    }
    Some(joined)
}

fn address(text: &str, context: TypingContext<'_>) -> Option<TypedInput> {
    if let Some(file) = file_path(text, context.home) {
        return Some(TypedInput::File(file));
    }
    if let Some((scheme, rest)) = split_scheme(text) {
        match with_scheme(text, &scheme, rest) {
            Reading::Is(input) => return Some(input),
            Reading::IsNot => return None,
            // `localhost:3000` and `ada:secret@host` look like they start with a scheme.
            Reading::Unsure => {}
        }
    }
    let bare = text.strip_prefix("//").unwrap_or(text);
    bare_host(bare, context.https_first).map(TypedInput::Address)
}

fn file_path(text: &str, home: Option<&str>) -> Option<String> {
    let path = match text.strip_prefix("~/") {
        Some(rest) => format!("{}/{rest}", home?.trim_end_matches('/')),
        None => text.to_owned(),
    };
    let relative = path.strip_prefix('/')?;
    // "/shrug" is more likely a word than a file at the root of the disk.
    let is_path = !relative.starts_with('/') && relative.contains(['/', '.']);
    if !is_path {
        return None;
    }
    Url::from_file_path(&path).ok().map(Into::into)
}

/// The scheme in lower case and what follows the colon.
fn split_scheme(text: &str) -> Option<(String, &str)> {
    let (scheme, rest) = text.split_once(':')?;
    let valid = scheme.starts_with(|c: char| c.is_ascii_alphabetic())
        && scheme
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-'));
    valid.then(|| (scheme.to_ascii_lowercase(), rest))
}

enum Reading {
    Is(TypedInput),
    IsNot,
    Unsure,
}

fn with_scheme(text: &str, scheme: &str, rest: &str) -> Reading {
    let accepted = match scheme {
        "http" | "https" => web_url(text).map(TypedInput::Address),
        "file" => file_url(text).map(TypedInput::File),
        "about" => rest
            .eq_ignore_ascii_case("blank")
            .then(|| TypedInput::Address("about:blank".into())),
        "view-source" => web_url(rest).map(|url| TypedInput::Address(format!("view-source:{url}"))),
        // Only pages that show something have such an address: opening one does nothing else.
        INTERNAL_SCHEME => rest
            .starts_with("//")
            .then(|| TypedInput::Internal(text.to_ascii_lowercase())),
        _ if is_refused(scheme) => None,
        _ if is_external(scheme) || rest.starts_with("//") => {
            external_url(text, rest).map(TypedInput::External)
        }
        _ => return Reading::Unsure,
    };
    accepted.map_or(Reading::IsNot, Reading::Is)
}

fn web_url(text: &str) -> Option<String> {
    let url = Url::parse(text).ok()?;
    let is_web = matches!(url.scheme(), "http" | "https");
    let has_host = url.host_str().is_some_and(|host| !host.is_empty());
    (is_web && has_host).then(|| url.into())
}

fn file_url(text: &str) -> Option<String> {
    let url = Url::parse(text).ok()?;
    let is_local_file = url.scheme() == "file" && url.host_str().is_none() && url.path() != "/";
    is_local_file.then(|| url.into())
}

fn external_url(text: &str, rest: &str) -> Option<String> {
    let has_target = !rest.trim_start_matches('/').is_empty();
    if !has_target || text.contains(char::is_whitespace) {
        return None;
    }
    Url::parse(text).ok().map(Into::into)
}

/// Host, port and the rest of an address typed without a scheme.
struct Bare<'a> {
    user: Option<&'a str>,
    host: &'a str,
    port: Option<u16>,
    rest: &'a str,
}

fn bare_host(text: &str, https_first: bool) -> Option<String> {
    let bare = split_bare(text)?;
    if !is_plausible(&bare) {
        return None;
    }
    let secure = match bare.port {
        Some(80) => false,
        Some(443) => true,
        _ => https_first && !is_local_host(bare.host),
    };
    let scheme = if secure { "https" } else { "http" };
    web_url(&format!("{scheme}://{text}"))
}

fn split_bare(text: &str) -> Option<Bare<'_>> {
    let end = text.find(['/', '?', '#']).unwrap_or(text.len());
    let (authority, rest) = text.split_at(end);
    if authority.contains(|c: char| c.is_whitespace() || c == '\\') {
        return None;
    }
    let (user, host_and_port) = match authority.rsplit_once('@') {
        Some(("", _)) => return None,
        Some((user, host)) => (Some(user), host),
        None => (None, authority),
    };
    let port_start = match host_and_port.rfind(']') {
        Some(bracket) => bracket + 1,
        None => host_and_port.find(':').unwrap_or(host_and_port.len()),
    };
    let (host, port) = host_and_port.split_at(port_start);
    let port = match port.strip_prefix(':') {
        Some("") | None if port.len() <= 1 => None,
        Some(digits) if digits.bytes().all(|b| b.is_ascii_digit()) => {
            Some(digits.parse().ok().filter(|port| *port > 0)?)
        }
        _ => return None,
    };
    Some(Bare {
        user,
        host,
        port,
        rest,
    })
}

fn is_plausible(bare: &Bare<'_>) -> bool {
    // "ada@example.com" is somebody's address, not a page.
    let is_mail = bare.port.is_none()
        && bare.rest.is_empty()
        && bare.user.is_some_and(|user| !user.contains(':'));
    if is_mail || bare.host.is_empty() {
        return false;
    }
    let is_number = bare.host.starts_with('[') || bare.host.parse::<Ipv4Addr>().is_ok();
    if is_number || bare.host.eq_ignore_ascii_case("localhost") {
        return true;
    }
    let name = bare.host.strip_suffix('.').unwrap_or(bare.host);
    if !name.split('.').all(is_label) {
        return false;
    }
    match name.rsplit_once('.') {
        Some((_, top)) => is_top_level(top),
        // A machine of the local network, named with a port or a final slash.
        None => {
            !name.bytes().all(|b| b.is_ascii_digit())
                && (bare
                    .port
                    .is_some_and(|port| port >= LOWEST_PORT_OF_BARE_NAME)
                    || bare.rest == "/")
        }
    }
}

fn is_label(label: &str) -> bool {
    !label.is_empty()
        && label.len() <= 63
        && !label.starts_with('-')
        && !label.ends_with('-')
        && label.chars().all(|c| {
            if c.is_ascii() {
                c.is_ascii_alphanumeric() || matches!(c, '-' | '_')
            } else {
                // Punctuation, some of which would be read as a dot.
                !matches!(u32::from(c), 0x80..=0xbf | 0x2000..=0x2bff | 0x3000..=0x3004 | 0x3008..=0x303f | 0xff00..=0xffff)
            }
        })
}

fn is_top_level(label: &str) -> bool {
    let label = label.to_lowercase();
    if LOCAL_ENDINGS.contains(&label.as_str()) || label == "arpa" {
        return true;
    }
    if !label.is_ascii() {
        // No top-level domain is written in accented Latin letters.
        return label.chars().count() >= 2 && !label.chars().any(is_latin);
    }
    if label.starts_with("xn--") {
        return true;
    }
    label.bytes().all(|b| b.is_ascii_alphabetic())
        && match label.len() {
            0 | 1 => false,
            2 => is_country(&label),
            _ => !is_file_ending(&label),
        }
}

fn is_latin(c: char) -> bool {
    c.is_ascii() || matches!(u32::from(c), 0xc0..=0x24f | 0x1e00..=0x1eff)
}

#[cfg(test)]
#[path = "typed_tests.rs"]
mod tests;
