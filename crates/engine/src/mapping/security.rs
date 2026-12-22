use super::address::is_local;
use solstice_domain::page::ConnectionSecurity;
use url::Url;

/// What Chromium knows about the connection behind a document.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Connection {
    pub(crate) encrypted: bool,
    /// The certificate was refused by Chromium and accepted by the user.
    pub(crate) certificate_error: bool,
    /// The document pulled in content over a readable connection.
    pub(crate) mixed_content: bool,
}

pub(crate) fn security(address: &str, connection: Connection) -> ConnectionSecurity {
    let address = address.strip_prefix("view-source:").unwrap_or(address);
    let Ok(url) = Url::parse(address) else {
        return ConnectionSecurity::Insecure;
    };
    match url.scheme() {
        "https" if connection.certificate_error => ConnectionSecurity::Broken,
        "https" if connection.encrypted && !connection.mixed_content => ConnectionSecurity::Secure,
        "http" if url.host().is_some_and(|host| is_local(&host)) => ConnectionSecurity::Local,
        "file" => ConnectionSecurity::Local,
        "about" | "chrome" | "devtools" => ConnectionSecurity::Internal,
        _ => ConnectionSecurity::Insecure,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ENCRYPTED: Connection = Connection {
        encrypted: true,
        certificate_error: false,
        mixed_content: false,
    };

    #[test]
    fn an_encrypted_site_is_secure() {
        assert_eq!(
            security("https://example.com/", ENCRYPTED),
            ConnectionSecurity::Secure
        );
    }

    #[test]
    fn an_accepted_bad_certificate_still_shows_as_broken() {
        let broken = Connection {
            certificate_error: true,
            ..ENCRYPTED
        };
        assert_eq!(
            security("https://example.com/", broken),
            ConnectionSecurity::Broken
        );
    }

    #[test]
    fn mixed_content_loses_the_secure_state() {
        let mixed = Connection {
            mixed_content: true,
            ..ENCRYPTED
        };
        assert_eq!(
            security("https://example.com/", mixed),
            ConnectionSecurity::Insecure
        );
    }

    #[test]
    fn this_machine_and_its_network_are_local() {
        for address in [
            "http://localhost:8080/",
            "http://127.0.0.1/",
            "http://[::1]/",
            "http://192.168.1.20/",
            "http://printer.local/",
            "file:///tmp/a.html",
        ] {
            let state = security(address, Connection::default());
            assert_eq!(state, ConnectionSecurity::Local, "{address}");
        }
    }

    #[test]
    fn a_plain_site_is_insecure_even_if_its_name_looks_local() {
        for address in [
            "http://example.com/",
            "http://localhost.example.com/",
            "data:text/html,x",
        ] {
            let state = security(address, Connection::default());
            assert_eq!(state, ConnectionSecurity::Insecure, "{address}");
        }
    }

    #[test]
    fn the_source_of_a_page_is_as_safe_as_the_page() {
        assert_eq!(
            security("view-source:https://example.com/", ENCRYPTED),
            ConnectionSecurity::Secure
        );
    }
}
