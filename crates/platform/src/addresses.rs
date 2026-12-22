//! Addresses that come from outside, or go outside.

use percent_encoding::{AsciiSet, CONTROLS, utf8_percent_encode};
use solstice_application::ports::system::SystemError;
use std::path::Path;
use url::Url;

/// Longer than any legitimate address; shorter than what trips other applications.
const MAX_LENGTH: usize = 8 * 1024;

/// Characters with a meaning for command interpreters. Nothing here goes through one, but the
/// application at the other end may be a script.
const RISKY: &AsciiSet = &CONTROLS
    .add(b' ')
    .add(b'"')
    .add(b'\'')
    .add(b'`')
    .add(b'$')
    .add(b'\\')
    .add(b'(')
    .add(b')')
    .add(b'<')
    .add(b'>')
    .add(b'{')
    .add(b'}')
    .add(b'|')
    .add(b'^');

/// Schemes we handle ourselves, and schemes that give access to files or run code. Handing one
/// over would at best loop back to us, at worst escape the rules of the web.
const NEVER_EXTERNAL: &[&str] = &[
    "about",
    "blob",
    "chrome",
    "chrome-extension",
    "data",
    "devtools",
    "file",
    "filesystem",
    "http",
    "https",
    "jar",
    "javascript",
    "res",
    "vbscript",
    "view-source",
    "ws",
    "wss",
];

/// Checks an address meant for another application, and writes it so that no character can be
/// misread on the way.
pub(crate) fn external(address: &str) -> Result<String, SystemError> {
    let refused = || SystemError::Refused(address.chars().take(100).collect());
    if address.len() > MAX_LENGTH || address.chars().any(char::is_control) {
        return Err(refused());
    }
    let url = Url::parse(address).map_err(|_| refused())?;
    if NEVER_EXTERNAL.contains(&url.scheme()) {
        return Err(refused());
    }
    Ok(utf8_percent_encode(url.as_str(), RISKY).to_string())
}

/// Checks an address another application, or another launch of ours, wants us to open.
pub(crate) fn received(address: &str) -> Option<String> {
    if address.len() > MAX_LENGTH {
        return None;
    }
    let url = Url::parse(address).ok()?;
    matches!(url.scheme(), "http" | "https" | "file").then(|| url.into())
}

/// Checks a file to give to another application. An absolute path cannot be mistaken for an option
/// or for an address.
pub(crate) fn existing(path: &Path) -> Result<&Path, SystemError> {
    if path.is_absolute() && path.exists() {
        Ok(path)
    } else {
        Err(SystemError::Refused(path.display().to_string()))
    }
}

/// The addresses among the arguments of the command line. Names of files that exist become
/// `file` addresses; options and everything else are left out.
pub fn command_line_addresses<'a>(
    arguments: impl IntoIterator<Item = &'a str>,
    directory: &Path,
) -> Vec<String> {
    arguments
        .into_iter()
        .filter(|argument| !argument.starts_with('-'))
        .filter_map(|argument| {
            received(argument).or_else(|| {
                let path = directory.join(argument).canonicalize().ok()?;
                Url::from_file_path(path).ok().map(Into::into)
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn addresses_for_other_applications_go_through() {
        for address in [
            "mailto:ada@example.com?subject=Hi",
            "tel:+33123456789",
            "zoommtg://zoom.us/join?confno=1",
        ] {
            assert_eq!(external(address).as_deref(), Ok(address));
        }
    }

    #[test]
    fn addresses_with_powers_stay_inside() {
        for address in [
            "file:///etc/passwd",
            "javascript:alert(1)",
            "JavaScript:alert(1)",
            "https://example.com/",
            "data:text/html,x",
            "not an address",
            "--help",
            "mailto:a\nb",
        ] {
            assert!(
                matches!(external(address), Err(SystemError::Refused(_))),
                "{address}"
            );
        }
    }

    proptest! {
        #[test]
        fn nothing_handed_over_can_be_read_as_a_command(body in "\\PC{0,40}") {
            if let Ok(address) = external(&format!("mailto:{body}")) {
                prop_assert!(address.starts_with("mailto:"));
                prop_assert!(!address.contains(|c: char| c.is_whitespace() || "\"'`$\\()|<>".contains(c)));
            }
        }
    }

    #[test]
    fn only_web_pages_and_files_are_accepted_from_outside() {
        assert_eq!(
            received("https://example.com"),
            Some("https://example.com/".into())
        );
        assert!(received("file:///home/ada/page.html").is_some());
        assert_eq!(received("javascript:alert(1)"), None);
        assert_eq!(received("solstice"), None);
    }

    #[test]
    fn the_command_line_accepts_addresses_and_files() {
        let directory = tempfile::tempdir().unwrap();
        std::fs::write(directory.path().join("a b.html"), "").unwrap();
        let arguments = ["--flag", "https://example.com/", "a b.html", "missing.html"];
        let addresses = command_line_addresses(arguments, directory.path());
        assert_eq!(addresses.len(), 2);
        assert_eq!(addresses[0], "https://example.com/");
        assert!(addresses[1].starts_with("file:///") && addresses[1].ends_with("/a%20b.html"));
    }
}
