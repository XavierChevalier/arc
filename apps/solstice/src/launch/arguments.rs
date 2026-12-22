//! The command line.

use solstice_platform::command_line_addresses;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Arguments {
    /// Keeps everything there instead of in the usual places: tests, portable installations.
    pub(super) directory: Option<PathBuf>,
    /// For containers, where Chromium cannot isolate its processes.
    pub(super) no_sandbox: bool,
    pub(super) shows_version: bool,
    pub(super) addresses: Vec<String>,
}

impl Arguments {
    /// `here` is the directory relative paths start from. Unknown options are ignored: desktops
    /// and tools add their own.
    pub(super) fn parse(arguments: impl IntoIterator<Item = OsString>, here: &Path) -> Self {
        let mut parsed = Self::default();
        let mut rest = Vec::new();
        let mut arguments = arguments.into_iter();
        while let Some(argument) = arguments.next() {
            match argument.to_str() {
                Some("--directory") => {
                    parsed.directory = arguments.next().map(|path| here.join(path));
                }
                Some("--no-sandbox") => parsed.no_sandbox = true,
                Some("--version") => parsed.shows_version = true,
                _ => rest.push(argument),
            }
        }
        let names = rest.iter().filter_map(|argument| argument.to_str());
        parsed.addresses = command_line_addresses(names, here);
        parsed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(line: &str) -> Arguments {
        let arguments = line.split_whitespace().map(OsString::from);
        Arguments::parse(arguments, Path::new("/here"))
    }

    #[test]
    fn a_plain_launch_has_no_wishes() {
        assert_eq!(parse(""), Arguments::default());
    }

    #[test]
    fn addresses_and_options_come_in_any_order() {
        let parsed = parse("https://a.test/ --directory data --no-sandbox https://b.test/");
        assert_eq!(parsed.directory, Some("/here/data".into()));
        assert!(parsed.no_sandbox);
        assert_eq!(parsed.addresses, ["https://a.test/", "https://b.test/"]);
    }

    #[test]
    fn a_directory_that_is_not_named_is_not_guessed() {
        assert_eq!(parse("--directory").directory, None);
    }
}
