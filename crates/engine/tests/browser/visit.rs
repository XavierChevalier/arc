//! A whole life of the engine in a process of its own: start, go through some steps, stop.

use crate::session::{Outcome, STORAGE, Session, title_of};
use solstice_application::ports::engine::{EngineEvent, EngineRequest, StorageKind};
use solstice_domain::ids::TabId;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitCode, Stdio};

const FLAG: &str = "--visit";
/// Clears the history and the cache, not what sites kept. A step that is none of these two is an
/// address to visit.
pub(crate) const FORGET_VISITS: &str = "forget-visits";
pub(crate) const FORGET_EVERYTHING: &str = "forget-everything";

/// Starts this program again to go through `steps` with the data kept in `directory`.
pub(crate) fn begin(directory: &Path, steps: &[&str]) -> Result<Child, String> {
    let program = std::env::current_exe().map_err(|error| error.to_string())?;
    Command::new(program)
        .arg(FLAG)
        .arg(directory)
        .args(steps)
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|error| error.to_string())
}

/// What this process was asked to do, if it was started for that.
pub(crate) fn asked() -> Option<(PathBuf, Vec<String>)> {
    let mut arguments = std::env::args().skip(1);
    (arguments.next()? == FLAG).then_some(())?;
    Some((arguments.next()?.into(), arguments.collect()))
}

/// Says the titles of the pages, one per line, once the engine is gone.
pub(crate) fn run(directory: &Path, steps: &[String]) -> ExitCode {
    let mut session = match Session::start(directory, crate::bare) {
        Ok(session) => session,
        Err(error) => {
            println!("{error}");
            return ExitCode::from(2);
        }
    };
    let mut titles = Vec::new();
    let outcome = steps
        .iter()
        .try_for_each(|step| take(&mut session, step, &mut titles));
    drop(session);
    println!("{}", titles.join("\n"));
    match outcome {
        Ok(()) => ExitCode::SUCCESS,
        Err(problem) => {
            println!("{problem}");
            ExitCode::FAILURE
        }
    }
}

fn take(session: &mut Session, step: &str, titles: &mut Vec<String>) -> Outcome {
    match step {
        FORGET_VISITS => forget(session, false),
        FORGET_EVERYTHING => forget(session, true),
        address => {
            let tab = session.open(address);
            let title = session.event("a title", |event| {
                title_of(event, tab).filter(|title| title.contains("was"))
            })?;
            titles.push(title);
            Ok(())
        }
    }
}

/// Once the pages are gone, like a user who tidies up at the end of the day.
fn forget(session: &mut Session, everything: bool) -> Outcome {
    let tabs = session.leave_all();
    session.wait("the pages to close", |session| {
        let is_gone = |tab: &TabId| session.events.contains(&EngineEvent::Closed { tab: *tab });
        tabs.iter().all(is_gone).then_some(())
    })?;
    let StorageKind::Persistent(profile) = STORAGE else {
        return Err("a private storage has nothing to forget".into());
    };
    session.request(EngineRequest::ClearData {
        profile,
        origin: None,
        cookies: everything,
        // It names every page it holds, and leaves with the history when the user wants it.
        cache: true,
    });
    Ok(())
}
