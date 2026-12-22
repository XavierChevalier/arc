//! What can go wrong while automating, said so that somebody can act on it.

use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Output, Stdio};
use std::time::Duration;
use thiserror::Error;

pub(crate) type Result<T> = std::result::Result<T, Failure>;

#[derive(Debug, Error)]
pub(crate) enum Failure {
    #[error("{path}: {source}")]
    File { path: PathBuf, source: io::Error },
    #[error("cannot run {program}: {source}")]
    Missing { program: String, source: io::Error },
    #[error("{program} failed ({status})")]
    Unsuccessful { program: String, status: ExitStatus },
    #[error("the answer of cargo is not readable: {0}")]
    Answer(#[from] serde_json::Error),
    #[error("the icon cannot be drawn: {0}")]
    Drawing(String),
    /// Everything else, in a sentence.
    #[error("{0}")]
    Refused(String),
}

impl Failure {
    /// To be used as `.map_err(Failure::at(path))`.
    pub(crate) fn at(path: &Path) -> impl FnOnce(io::Error) -> Self + '_ {
        move |source| Self::File {
            path: path.to_owned(),
            source,
        }
    }
}

/// Runs a program whose messages go to the terminal.
pub(crate) fn run(command: &mut Command) -> Result<()> {
    let status = command
        .status()
        .map_err(|source| missing(command, source))?;
    successful(command, status)
}

/// Tries again after each pause what may fail for reasons that pass. The last failure counts.
pub(crate) fn insist(
    pauses: &[Duration],
    rest: impl Fn(Duration),
    mut attempt: impl FnMut() -> Result<()>,
) -> Result<()> {
    for pause in pauses {
        match attempt() {
            Ok(()) => return Ok(()),
            Err(failure) => eprintln!("{failure}; trying again in {} s", pause.as_secs()),
        }
        rest(*pause);
    }
    attempt()
}

/// Runs a program and returns what it wrote. Its errors go to the terminal.
pub(crate) fn output(command: &mut Command) -> Result<Vec<u8>> {
    let Output { status, stdout, .. } = command
        .stderr(Stdio::inherit())
        .output()
        .map_err(|source| missing(command, source))?;
    successful(command, status).map(|()| stdout)
}

fn missing(command: &Command, source: io::Error) -> Failure {
    Failure::Missing {
        program: name(command),
        source,
    }
}

fn successful(command: &Command, status: ExitStatus) -> Result<()> {
    if status.success() {
        return Ok(());
    }
    Err(Failure::Unsuccessful {
        program: name(command),
        status,
    })
}

fn name(command: &Command) -> String {
    command.get_program().to_string_lossy().into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    const PAUSES: [Duration; 2] = [Duration::from_secs(5), Duration::from_secs(10)];

    /// Fails so many times before it works. Tells the end, the attempts and the pauses.
    fn insist_on(failures: usize) -> (Result<()>, usize, Vec<Duration>) {
        let (mut attempts, rests) = (0, RefCell::new(Vec::new()));
        let end = insist(
            &PAUSES,
            |pause| rests.borrow_mut().push(pause),
            || {
                attempts += 1;
                if attempts > failures {
                    return Ok(());
                }
                Err(Failure::Refused(format!("busy, time {attempts}")))
            },
        );
        (end, attempts, rests.into_inner())
    }

    #[test]
    fn what_works_at_once_is_done_once() {
        let (end, attempts, rests) = insist_on(0);
        assert!(end.is_ok());
        assert_eq!((attempts, rests), (1, vec![]));
    }

    #[test]
    fn what_fails_for_a_while_is_tried_again_after_each_pause() {
        let (end, attempts, rests) = insist_on(2);
        assert!(end.is_ok());
        assert_eq!((attempts, rests), (3, PAUSES.to_vec()));
    }

    #[test]
    fn what_never_works_ends_with_the_last_failure() {
        let (end, attempts, _) = insist_on(usize::MAX);
        assert_eq!(end.unwrap_err().to_string(), "busy, time 3");
        assert_eq!(attempts, 3);
    }
}
