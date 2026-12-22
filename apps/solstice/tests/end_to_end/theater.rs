//! Plays the checks, each act in its own process, and says how it went.

use crate::act::Asked;
use crate::checks::Check;
use std::io::{self, Read};
use std::process::{Child, Command, ExitCode, Stdio};
use std::thread;
use std::time::{Duration, Instant};

/// Long enough for a busy machine; a scenario takes a few seconds.
const PATIENCE: Duration = Duration::from_secs(180);
const GLANCE: Duration = Duration::from_millis(20);
/// Start of the lines that are of interest although the check passed.
pub(crate) const NOTE: &str = "note: ";

pub(crate) fn run(checks: &[Check]) -> ExitCode {
    println!("\nrunning {} checks", checks.len());
    let mut failures = 0;
    for check in checks {
        let start = Instant::now();
        let outcome = play(check);
        let time = start.elapsed().as_millis();
        match outcome {
            Ok(notes) => {
                println!("check {} ... ok ({time} ms)", check.name);
                for note in notes {
                    println!("    {note}");
                }
            }
            Err(problem) => {
                failures += 1;
                println!("check {} ... FAILED ({time} ms)\n{problem}", check.name);
            }
        }
    }
    if failures == 0 {
        return ExitCode::SUCCESS;
    }
    println!("\n{failures} of {} checks failed", checks.len());
    ExitCode::FAILURE
}

/// Plays every act, and returns what they had to say.
fn play(check: &Check) -> Result<Vec<String>, String> {
    let directory = tempfile::tempdir().map_err(|error| error.to_string())?;
    let mut notes = Vec::new();
    for act in 0..check.acts.len() {
        let asked = Asked {
            check: check.name.into(),
            act,
            directory: directory.path().into(),
        };
        let said = play_act(&asked).map_err(|error| format!("act {}: {error}", act + 1))?;
        let said = said.lines().filter_map(|line| line.strip_prefix(NOTE));
        notes.extend(said.map(str::to_owned));
    }
    Ok(notes)
}

fn play_act(asked: &Asked) -> Result<String, String> {
    let program = std::env::current_exe().map_err(|error| error.to_string())?;
    let mut child = Command::new(program)
        .args(asked.arguments())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| error.to_string())?;
    let said = listen(child.stdout.take());
    let complaints = listen(child.stderr.take());
    let outcome = wait(&mut child).map_err(|error| error.to_string())?;
    let said = said.join().unwrap_or_default();
    match outcome {
        Some(status) if status.success() => Ok(said),
        outcome => {
            let end = match outcome {
                Some(status) => format!("it ended with {status}"),
                None => "it did not end in time".into(),
            };
            let complaints = complaints.join().unwrap_or_default();
            Err(format!("{end}\n{said}\n{complaints}"))
        }
    }
}

/// Reads as it comes: a full pipe would block the process.
fn listen(pipe: Option<impl Read + Send + 'static>) -> thread::JoinHandle<String> {
    thread::spawn(move || {
        let mut bytes = Vec::new();
        if let Some(mut pipe) = pipe {
            let read: io::Result<_> = pipe.read_to_end(&mut bytes);
            if let Err(error) = read {
                println!("the output of an act is lost: {error}");
            }
        }
        String::from_utf8_lossy(&bytes).into_owned()
    })
}

fn wait(child: &mut Child) -> io::Result<Option<std::process::ExitStatus>> {
    let deadline = Instant::now() + PATIENCE;
    while Instant::now() < deadline {
        if let Some(status) = child.try_wait()? {
            return Ok(Some(status));
        }
        thread::sleep(GLANCE);
    }
    child.kill()?;
    child.wait()?;
    Ok(None)
}
