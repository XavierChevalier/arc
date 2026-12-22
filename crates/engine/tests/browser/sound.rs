//! Hears what Chromium plays: it is told to play on a card that is only a pipe. It chooses its card
//! once and for all, so each check that listens has a Chromium of its own, in another process.

use crate::session::{Outcome, Session};
use solstice_engine::EngineOptions;
use std::fs::OpenOptions;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

const FLAG: &str = "--listen";

pub(crate) type Hearing = fn(&mut Session, &Card) -> Outcome;

/// Runs a check that listens in another process.
pub(crate) fn hear(name: &str) -> Outcome {
    let program = std::env::current_exe().map_err(|error| error.to_string())?;
    let output = Command::new(program)
        .args([FLAG, name])
        // Chromium prefers PulseAudio when there is one, and would play for everyone.
        .env("PULSE_SERVER", "/nowhere")
        .output()
        .map_err(|error| error.to_string())?;
    if output.status.success() {
        return Ok(());
    }
    Err(String::from_utf8_lossy(&output.stdout).trim().to_owned())
}

/// The check this process was started for, if it listens.
pub(crate) fn asked() -> Option<String> {
    let mut arguments = std::env::args().skip(1);
    (arguments.next()? == FLAG).then(|| arguments.next())?
}

pub(crate) fn run(check: Hearing) -> ExitCode {
    match listen(check) {
        Ok(()) => ExitCode::SUCCESS,
        Err(problem) => {
            println!("{problem}");
            ExitCode::FAILURE
        }
    }
}

fn listen(check: Hearing) -> Outcome {
    let directory = tempfile::tempdir().map_err(|error| error.to_string())?;
    let card = Card::new(directory.path())?;
    let mut session = Session::start(directory.path(), |options| card.plug(crate::bare(options)))?;
    check(&mut session, &card)
}

/// Bytes in a slice of sound: two channels of 48 000 numbers of 16 bits per second.
const SLICE: usize = 3840;
/// How long it lasts. A card that takes everything at once would be at the end of a song before
/// anyone hears it.
const PACE: Duration = Duration::from_millis(20);
/// A tone is heard in every slice. This much without one is silence, even on a busy machine.
const SILENCE: Duration = Duration::from_millis(600);
/// Far below what the tones of these checks reach, far above what rounding leaves.
const LOUD: u16 = 1000;

pub(crate) struct Card {
    pipe: PathBuf,
    last_heard: Arc<Mutex<Option<Instant>>>,
}

impl Card {
    fn new(directory: &Path) -> Result<Self, String> {
        let pipe = directory.join("card");
        let made = Command::new("mkfifo").arg(&pipe).status();
        if !made.is_ok_and(|status| status.success()) {
            return Err("the card could not be made".to_owned());
        }
        // Open for writing too: it then neither waits for Chromium nor ends with a stream.
        let mut sound = OpenOptions::new()
            .read(true)
            .write(true)
            .open(&pipe)
            .map_err(|error| error.to_string())?;
        let last_heard = Arc::new(Mutex::new(None));
        let heard = Arc::clone(&last_heard);
        thread::spawn(move || {
            let mut slice = [0; SLICE];
            while sound.read_exact(&mut slice).is_ok() {
                if is_loud(&slice) {
                    *heard.lock().unwrap_or_else(PoisonError::into_inner) = Some(Instant::now());
                }
                thread::sleep(PACE);
            }
        });
        Ok(Self { pipe, last_heard })
    }

    fn plug(&self, mut options: EngineOptions) -> EngineOptions {
        // The library of ALSA knows how to play in a file.
        let device = format!("file:{},raw", self.pipe.display());
        options
            .extra_switches
            .push(("alsa-output-device".into(), Some(device)));
        options
    }

    fn last_heard(&self) -> Option<Instant> {
        *self
            .last_heard
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn was_heard(&self) -> bool {
        self.last_heard().is_some()
    }

    /// Waits for something to be heard from now on.
    pub(crate) fn sounds(&self, session: &mut Session) -> Outcome {
        let start = Instant::now();
        session.wait("a sound", |_| {
            self.last_heard().filter(|heard| *heard > start).map(|_| ())
        })
    }

    /// Waits for a silence that starts now or later.
    pub(crate) fn falls_silent(&self, session: &mut Session) -> Outcome {
        let start = Instant::now();
        session.wait("a silence", |_| {
            let since = self.last_heard().map_or(start, |heard| heard.max(start));
            (since.elapsed() > SILENCE).then_some(())
        })
    }
}

fn is_loud(slice: &[u8]) -> bool {
    let (samples, _) = slice.as_chunks();
    samples
        .iter()
        .any(|sample| i16::from_le_bytes(*sample).unsigned_abs() > LOUD)
}
