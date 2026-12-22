//! The errors of the network, in the words of people.

use super::absent::Notice;
use super::names::host_in;
use crate::words::Words;
use solstice_domain::page::PageError;
use std::borrow::Cow;

type Said = Cow<'static, str>;

pub(super) fn explain(words: Words, error: &PageError) -> Notice {
    let host = host_in(&error.url).unwrap_or_else(|| words.trouble_this_page().into_owned());
    let (icon, title, hint) = said(words, &error.name, &host);
    Notice {
        icon,
        title,
        hint,
        code: Some(error.name.clone()),
    }
}

/// By the symbolic name: the numbers are the same thing, less clear.
fn said(words: Words, name: &str, host: &str) -> (&'static str, Said, Said) {
    match name.strip_prefix("ERR_").unwrap_or(name) {
        "INTERNET_DISCONNECTED"
        | "NETWORK_CHANGED"
        | "ADDRESS_UNREACHABLE"
        | "NETWORK_IO_SUSPENDED" => (
            "unplug",
            words.trouble_offline(),
            words.trouble_offline_hint(),
        ),
        "NAME_NOT_RESOLVED"
        | "NAME_RESOLUTION_FAILED"
        | "ICANN_NAME_COLLISION"
        | "DNS_TIMED_OUT" => (
            "compass",
            words.trouble_unknown_host(host),
            words.trouble_unknown_host_hint(),
        ),
        "CONNECTION_REFUSED" | "CONNECTION_FAILED" => (
            "globe",
            words.trouble_refused(host),
            words.trouble_refused_hint(),
        ),
        "CONNECTION_TIMED_OUT" | "TIMED_OUT" => (
            "hourglass",
            words.trouble_slow(host),
            words.trouble_slow_hint(),
        ),
        "CONNECTION_RESET"
        | "CONNECTION_CLOSED"
        | "CONNECTION_ABORTED"
        | "EMPTY_RESPONSE"
        | "INCOMPLETE_CHUNKED_ENCODING"
        | "HTTP2_PROTOCOL_ERROR"
        | "QUIC_PROTOCOL_ERROR" => ("unplug", words.trouble_cut(host), words.trouble_cut_hint()),
        "TOO_MANY_REDIRECTS" => (
            "loop",
            words.trouble_redirects(host),
            words.trouble_redirects_hint(),
        ),
        "BLOCKED_BY_CLIENT"
        | "BLOCKED_BY_ADMINISTRATOR"
        | "BLOCKED_BY_RESPONSE"
        | "ACCESS_DENIED"
        | "NETWORK_ACCESS_DENIED"
        | "BLOCKED_BY_CSP" => (
            "shield",
            words.trouble_blocked(),
            words.trouble_blocked_hint(),
        ),
        "FILE_NOT_FOUND" => (
            "compass",
            words.trouble_no_file(),
            words.trouble_no_file_hint(),
        ),
        "INVALID_URL"
        | "UNKNOWN_URL_SCHEME"
        | "DISALLOWED_URL_SCHEME"
        | "UNSAFE_PORT"
        | "ADDRESS_INVALID" => (
            "compass",
            words.trouble_address(),
            words.trouble_address_hint(),
        ),
        other if other.starts_with("CERT_") || other.starts_with("SSL_") => (
            "lock-open",
            words.trouble_unsafe(host),
            words.trouble_unsafe_hint(),
        ),
        _ => (
            "warning",
            words.trouble_other(host),
            words.trouble_other_hint(),
        ),
    }
}
