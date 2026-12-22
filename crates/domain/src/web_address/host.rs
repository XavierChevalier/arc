//! The host part of an address.

use super::known_names::LOCAL_ENDINGS;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use url::Url;

/// The host of an address, in lower case and in its ASCII form; IPv6 keeps its brackets.
pub fn host_of(url: &str) -> Option<String> {
    let parsed = Url::parse(url.trim()).ok()?;
    // These two wrap the address that matters.
    if matches!(parsed.scheme(), "blob" | "view-source") {
        return host_of(parsed.path());
    }
    parsed
        .host_str()
        .filter(|host| !host.is_empty())
        .map(str::to_ascii_lowercase)
}

/// `www.example.com` → `example.com`. A bare `www.com` is left alone.
pub fn without_www(host: &str) -> &str {
    match host.get(..4) {
        Some(prefix) if prefix.eq_ignore_ascii_case("www.") && host[4..].contains('.') => {
            &host[4..]
        }
        _ => host,
    }
}

/// Does the name stay on this machine or on the local network? Such hosts rarely have a
/// certificate, and nobody on the internet can sit between them and the user.
pub fn is_local_host(host: &str) -> bool {
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    let address = host.trim_start_matches('[').trim_end_matches(']');
    match address.parse::<IpAddr>() {
        Ok(IpAddr::V4(address)) => is_local_v4(address),
        Ok(IpAddr::V6(address)) => is_local_v6(address),
        Err(_) if host.is_empty() => false,
        Err(_) => {
            !host.contains('.')
                || LOCAL_ENDINGS.iter().any(|ending| {
                    host.strip_suffix(ending)
                        .is_some_and(|rest| rest.ends_with('.'))
                })
        }
    }
}

fn is_local_v4(address: Ipv4Addr) -> bool {
    let [first, second, ..] = address.octets();
    // 100.64.0.0/10 is shared address space, used by private overlay networks.
    let shared = first == 100 && (64..128).contains(&second);
    shared
        || address.is_loopback()
        || address.is_private()
        || address.is_link_local()
        || address.is_unspecified()
}

fn is_local_v6(address: Ipv6Addr) -> bool {
    if let Some(mapped) = address.to_ipv4_mapped() {
        return is_local_v4(mapped);
    }
    address.is_loopback()
        || address.is_unspecified()
        || address.is_unique_local()
        || address.is_unicast_link_local()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_host_is_lower_case_ascii() {
        assert_eq!(
            host_of("https://WWW.Example.com:8080/a").as_deref(),
            Some("www.example.com")
        );
        assert_eq!(
            host_of("https://münchen.de/").as_deref(),
            Some("xn--mnchen-3ya.de")
        );
        assert_eq!(host_of("http://[::1]:3000/").as_deref(), Some("[::1]"));
    }

    #[test]
    fn a_wrapped_address_has_the_host_of_what_it_wraps() {
        assert_eq!(
            host_of("blob:https://example.com/0f-1").as_deref(),
            Some("example.com")
        );
        assert_eq!(
            host_of("view-source:https://example.com/").as_deref(),
            Some("example.com")
        );
    }

    #[test]
    fn what_has_no_host_gives_none() {
        for url in [
            "",
            "about:blank",
            "mailto:ada@example.com",
            "file:///etc/hosts",
            "words",
        ] {
            assert_eq!(host_of(url), None, "{url}");
        }
    }

    #[test]
    fn www_is_dropped_only_in_front_of_a_full_name() {
        assert_eq!(without_www("www.example.com"), "example.com");
        assert_eq!(without_www("WWW.example.com"), "example.com");
        assert_eq!(without_www("www.com"), "www.com");
        assert_eq!(without_www("wwwx.example.com"), "wwwx.example.com");
        assert_eq!(without_www("éé.fr"), "éé.fr");
    }

    #[test]
    fn local_names_and_private_ranges_are_local() {
        for host in [
            "localhost",
            "app.localhost",
            "printer.local",
            "nas",
            "router.home.arpa",
            "127.0.0.1",
            "10.1.2.3",
            "172.16.0.1",
            "192.168.1.1",
            "169.254.0.1",
            "100.100.1.1",
            "0.0.0.0",
            "[::1]",
            "[fd00::1]",
            "[fe80::1]",
            "[::ffff:192.168.1.1]",
            "LOCALHOST.",
        ] {
            assert!(is_local_host(host), "{host}");
        }
    }

    #[test]
    fn public_names_and_addresses_are_not_local() {
        for host in [
            "example.com",
            "notlocalhost.com",
            "mylocal.dev",
            "xlocal.com",
            "8.8.8.8",
            "172.32.0.1",
            "[2606:4700::1]",
            "",
        ] {
            assert!(!is_local_host(host), "{host}");
        }
    }
}
