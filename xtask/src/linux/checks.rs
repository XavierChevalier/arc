//! What a program built here asks of the machines it will run on.

use crate::failure::{Failure, Result, output};
use crate::product::{NAME, VERSION};
use std::path::Path;
use std::process::Command;

/// Oldest version of the C library that knows every function the program calls: the loader finds
/// their versions in the file as `GLIBC_2.35`.
pub(super) fn oldest_glibc(program: &[u8]) -> Option<(u32, u32)> {
    const MARK: &[u8] = b"GLIBC_";
    let marks = program
        .windows(MARK.len())
        .enumerate()
        .filter(|(_, bytes)| *bytes == MARK);
    marks
        .filter_map(|(at, _)| version(&program[at + MARK.len()..]))
        .max()
}

/// `2.35` at the start of the bytes. A third number, as in `2.2.5`, makes no difference here.
fn version(bytes: &[u8]) -> Option<(u32, u32)> {
    let end = bytes
        .iter()
        .position(|byte| !byte.is_ascii_digit() && *byte != b'.')
        .unwrap_or(bytes.len());
    let text = std::str::from_utf8(&bytes[..end]).ok()?;
    let mut numbers = text.split('.').map(str::parse);
    Some((numbers.next()?.ok()?, numbers.next()?.ok()?))
}

/// Starts the packaged program, which loads Chromium and says its version.
pub(super) fn starts(program: &Path) -> Result<()> {
    // Nothing of this terminal, nor of cargo, may help it to find its libraries.
    let mut command = Command::new(program);
    command.env_clear().arg("--version");
    let answer = String::from_utf8_lossy(&output(&mut command)?).into_owned();
    if answer.trim() == format!("{NAME} {VERSION}") {
        Ok(())
    } else {
        Err(Failure::Refused(format!(
            "{} was expected to say its version, and said: {answer}",
            program.display()
        )))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_most_recent_function_decides() {
        let program = b"\0GLIBC_2.2.5\0GLIBC_2.35\0printf\0GLIBC_2.4\0GLIBC_PRIVATE\0";
        assert_eq!(oldest_glibc(program), Some((2, 35)));
    }

    #[test]
    fn a_program_that_calls_nothing_asks_for_nothing() {
        assert_eq!(oldest_glibc(b"GLIBC_ and no number"), None);
        assert_eq!(oldest_glibc(b""), None);
    }

    #[test]
    fn a_program_that_says_something_else_is_refused() {
        assert!(starts(Path::new("/bin/echo")).is_err());
        assert!(starts(Path::new("/nowhere/program")).is_err());
    }
}
