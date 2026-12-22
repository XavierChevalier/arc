//! What can go wrong while automating, said so that somebody can act on it.

use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Output, Stdio};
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
