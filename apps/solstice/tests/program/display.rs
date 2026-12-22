//! A display in memory, and what is on it.

use std::fs;
use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use tempfile::TempDir;

/// An X server that writes its screen in a file.
pub(crate) struct Display {
    server: Child,
    number: String,
    directory: TempDir,
}

impl Display {
    /// `None` where there is no `Xvfb`.
    pub(crate) fn start() -> Option<Self> {
        let directory = tempfile::tempdir().expect("a directory");
        let mut server = Command::new("Xvfb")
            .args(["-screen", "0", "1280x800x24", "-nolisten", "tcp"])
            // It chooses a free number and says which.
            .args(["-displayfd", "1", "-fbdir"])
            .arg(directory.path())
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .ok()?;
        let mut number = String::new();
        let output = server.stdout.take().expect("a pipe");
        BufReader::new(output)
            .read_line(&mut number)
            .expect("the number of the display");
        Some(Self {
            server,
            number: number.trim().to_owned(),
            directory,
        })
    }

    pub(crate) fn name(&self) -> String {
        format!(":{}", self.number)
    }

    /// Where the screen is written.
    fn file(&self) -> PathBuf {
        self.directory.path().join("Xvfb_screen0")
    }

    /// How much of the screen has a colour, from 0 to 1; `None` when it is nowhere.
    pub(crate) fn share_of(&self, [red, green, blue]: [u8; 3]) -> Option<f32> {
        let file = fs::read(self.file()).ok()?;
        let pixels = pixels(&file)?;
        let wanted = [blue, green, red];
        let found = pixels
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|pixel| pixel[..3] == wanted);
        let share = found.count() as f32 / (pixels.len() / 4) as f32;
        (share > 0.0).then_some(share)
    }
}

/// The pixels of a file in the format of `xwd`: a header, a table of colours, then rows of
/// blue, green, red and nothing.
fn pixels(file: &[u8]) -> Option<&[u8]> {
    const COLORS: usize = 19;
    const COLOR_BYTES: usize = 12;
    let number = |rank: usize| {
        let bytes = file.get(rank * 4..rank * 4 + 4)?;
        let bytes: [u8; 4] = bytes.try_into().ok()?;
        usize::try_from(u32::from_be_bytes(bytes)).ok()
    };
    file.get(number(0)? + number(COLORS)? * COLOR_BYTES..)
}

impl Drop for Display {
    fn drop(&mut self) {
        // Nothing else needs it any more.
        let _ = self.server.kill();
        let _ = self.server.wait();
    }
}
