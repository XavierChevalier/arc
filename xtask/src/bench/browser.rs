//! The browsers that are compared, started and stopped like a user would.

use crate::failure::{Failure, Result, output};
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

/// Time given to a browser to save its data and leave.
const FAREWELL: Duration = Duration::from_secs(8);
/// Somebody who has seen the welcome already, and for whom addresses given at the launch become tabs
/// of one window, as in other browsers. Each would otherwise get a small window of its own, on
/// screen at the same time as the others.
const HABITS: [(&str, &str); 2] = [
    (
        "session.json",
        r#"{"version":0,"value":{"windows":[],"welcomed":true}}"#,
    ),
    (
        "settings.json",
        r#"{"version":0,"value":{"external_links":"active-space"}}"#,
    ),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Ours,
    /// Any browser that takes the options of Chromium.
    Chromium,
}

#[derive(Clone, Debug)]
pub(super) struct Browser {
    pub(super) name: String,
    kind: Kind,
    program: PathBuf,
    options: Vec<String>,
}

impl Browser {
    pub(super) fn ours(program: &Path, options: &[String]) -> Self {
        Self {
            name: "Solstice".into(),
            kind: Kind::Ours,
            program: program.into(),
            options: options.to_vec(),
        }
    }

    pub(super) fn other(program: &Path, options: &[String]) -> Result<Self> {
        let version = output(Command::new(program).arg("--version"))?;
        Ok(Self {
            name: String::from_utf8_lossy(&version).trim().to_owned(),
            kind: Kind::Chromium,
            program: program.into(),
            options: options.to_vec(),
        })
    }

    /// Starts with nothing but what `directory` holds, for the first time if it is empty.
    pub(super) fn start(&self, directory: &Path, addresses: &[String]) -> Result<Running> {
        let mut command = Command::new(&self.program);
        match self.kind {
            Kind::Ours => {
                greet(directory)?;
                command.arg("--directory").arg(directory);
            }
            Kind::Chromium => {
                let mut data = std::ffi::OsString::from("--user-data-dir=");
                data.push(directory);
                command.arg(data).args([
                    "--no-first-run",
                    "--no-default-browser-check",
                    "--password-store=basic",
                    "--window-size=1280,800",
                ]);
            }
        }
        let path = directory.join("messages.txt");
        let messages = File::create(&path).map_err(Failure::at(&path))?;
        command.args(&self.options).args(addresses);
        command
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(messages);
        let start = Instant::now();
        let child = command.spawn().map_err(|source| Failure::Missing {
            program: self.program.display().to_string(),
            source,
        })?;
        Ok(Running { child, start })
    }
}

fn greet(directory: &Path) -> Result<()> {
    let documents = directory.join("data/documents");
    fs::create_dir_all(&documents).map_err(Failure::at(&documents))?;
    for (name, document) in HABITS {
        let path = documents.join(name);
        if !path.exists() {
            fs::write(&path, document).map_err(Failure::at(&path))?;
        }
    }
    Ok(())
}

/// A browser under way. It does not outlive this.
#[derive(Debug)]
pub(super) struct Running {
    child: Child,
    pub(super) start: Instant,
}

impl Running {
    pub(super) fn id(&self) -> u32 {
        self.child.id()
    }

    fn has_left(&mut self) -> bool {
        // An error means that there is nobody to wait for.
        !matches!(self.child.try_wait(), Ok(None))
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        let mut asked = Command::new("kill");
        // The rest makes sure that it leaves, whatever comes of asking.
        let _ = asked.arg(self.id().to_string()).status();
        let end = Instant::now() + FAREWELL;
        while !self.has_left() && Instant::now() < end {
            std::thread::sleep(Duration::from_millis(20));
        }
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
