//! A whole life of the engine in a process of its own: start, show one page, stop.

use crate::session::{Session, title_of};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitCode, Stdio};

const FLAG: &str = "--visit";

/// Starts this program again to visit `url` with the data kept in `directory`.
pub(crate) fn begin(directory: &Path, url: &str) -> Result<Child, String> {
    let program = std::env::current_exe().map_err(|error| error.to_string())?;
    Command::new(program)
        .arg(FLAG)
        .arg(directory)
        .arg(url)
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|error| error.to_string())
}

/// What this process was asked to visit, if it was started for that.
pub(crate) fn asked() -> Option<(PathBuf, String)> {
    let mut arguments = std::env::args().skip(1);
    (arguments.next()? == FLAG).then_some(())?;
    Some((arguments.next()?.into(), arguments.next()?))
}

/// Says the title of the page once the engine is gone.
pub(crate) fn run(directory: &Path, url: &str) -> ExitCode {
    let mut session = match Session::start(directory, crate::bare) {
        Ok(session) => session,
        Err(error) => {
            println!("{error}");
            return ExitCode::from(2);
        }
    };
    let tab = session.open(url);
    let title = session.event("a title", |event| {
        title_of(event, tab).filter(|t| t.contains("was"))
    });
    drop(session);
    match title {
        Ok(title) => {
            println!("{title}");
            ExitCode::SUCCESS
        }
        Err(problem) => {
            println!("{problem}");
            ExitCode::FAILURE
        }
    }
}
