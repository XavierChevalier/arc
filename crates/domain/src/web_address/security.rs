//! How much the connection to a page can be trusted.

use super::host::{host_of, is_local_host};
use super::schemes::INTERNAL_SCHEME;
use crate::page::ConnectionSecurity;
use url::Url;

/// Classifies the connection behind an address. `certificate_rejected` tells that the user went
/// on in spite of a certificate error.
pub fn connection_security(url: &str, certificate_rejected: bool) -> ConnectionSecurity {
    let Ok(parsed) = Url::parse(url.trim()) else {
        return ConnectionSecurity::Insecure;
    };
    match parsed.scheme() {
        "https" if certificate_rejected => ConnectionSecurity::Broken,
        "https" => ConnectionSecurity::Secure,
        "http" if host_of(url).is_some_and(|host| is_local_host(&host)) => {
            ConnectionSecurity::Local
        }
        "file" => ConnectionSecurity::Local,
        "about" | INTERNAL_SCHEME => ConnectionSecurity::Internal,
        "blob" | "view-source" => connection_security(parsed.path(), certificate_rejected),
        _ => ConnectionSecurity::Insecure,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_kind_of_address_has_its_class() {
        for (url, expected) in [
            ("https://example.com/", ConnectionSecurity::Secure),
            ("http://example.com/", ConnectionSecurity::Insecure),
            ("http://localhost:3000/", ConnectionSecurity::Local),
            ("http://192.168.0.10/", ConnectionSecurity::Local),
            ("file:///home/ada/a.html", ConnectionSecurity::Local),
            ("about:blank", ConnectionSecurity::Internal),
            ("solstice://library", ConnectionSecurity::Internal),
            ("data:text/html,hi", ConnectionSecurity::Insecure),
            ("blob:https://example.com/1", ConnectionSecurity::Secure),
            (
                "view-source:http://example.com/",
                ConnectionSecurity::Insecure,
            ),
            ("nonsense", ConnectionSecurity::Insecure),
        ] {
            assert_eq!(connection_security(url, false), expected, "{url}");
        }
    }

    #[test]
    fn a_rejected_certificate_breaks_only_encrypted_connections() {
        assert_eq!(
            connection_security("https://example.com/", true),
            ConnectionSecurity::Broken
        );
        assert_eq!(
            connection_security("http://example.com/", true),
            ConnectionSecurity::Insecure
        );
    }
}
