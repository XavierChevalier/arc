//! Running the tools of the desktop, without a shell.

use std::ffi::OsStr;
use std::io;
use std::path::PathBuf;
use std::process::{Command, ExitStatus, Stdio};
use std::thread;

#[derive(Clone, Debug, Default)]
pub(super) struct Programs {
    /// Where to find them; `PATH` when absent.
    pub(super) directory: Option<PathBuf>,
}

impl Programs {
    /// Starts a program and forgets it.
    pub(super) fn launch(&self, name: &str, argument: impl AsRef<OsStr>) -> io::Result<()> {
        let mut child = self
            .command(name)
            .arg(argument)
            .stdout(Stdio::null())
            .spawn()?;
        // Without anybody to read its result, a finished process would stay in the process table.
        thread::Builder::new()
            .name("reaper".into())
            .spawn(move || child.wait())?;
        Ok(())
    }

    /// Runs a program to its end and returns what it wrote. `None` when it failed.
    pub(super) fn ask(&self, name: &str, arguments: &[&str]) -> Option<String> {
        let output = self.command(name).args(arguments).output().ok()?;
        if !output.status.success() {
            tracing::warn!(program = name, status = %output.status, "a program failed");
            return None;
        }
        Some(String::from_utf8_lossy(&output.stdout).trim().to_owned())
    }

    /// Runs a program to its end. An error means that it could not be started.
    pub(super) fn run(&self, name: &str, arguments: &[&str]) -> io::Result<ExitStatus> {
        let mut command = self.command(name);
        command.args(arguments).stdout(Stdio::null()).status()
    }

    fn command(&self, name: &str) -> Command {
        use std::os::unix::process::CommandExt;
        let mut command = match &self.directory {
            Some(directory) => Command::new(directory.join(name)),
            None => Command::new(name),
        };
        command
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            // Closing us from a terminal must not close what we opened.
            .process_group(0);
        command
    }
}

#[cfg(test)]
pub(super) mod testing {
    use super::Programs;
    use std::io::Write;
    use std::path::Path;
    use std::process::{Command, Stdio};
    use tempfile::TempDir;

    /// Shell scripts in the place of the real programs.
    pub(in crate::linux) fn scripts(scripts: &[(&str, &str)]) -> (TempDir, Programs) {
        let directory = tempfile::tempdir().unwrap();
        for (name, body) in scripts {
            let script = format!("#!/bin/sh\ncd '{}'\n{body}\n", directory.path().display());
            write_program(&directory.path().join(name), &script);
        }
        let programs = Programs {
            directory: Some(directory.path().into()),
        };
        (directory, programs)
    }

    /// Has somebody else write the file. A program that another test starts meanwhile holds, for a
    /// moment, everything this process has open, and Linux does not run a file that is being
    /// written.
    fn write_program(path: &Path, content: &str) {
        let mut writer = Command::new("sh")
            .args(["-c", r#"cat > "$0" && chmod 755 "$0""#])
            .arg(path)
            .stdin(Stdio::piped())
            .spawn()
            .unwrap();
        let mut stdin = writer.stdin.take().unwrap();
        stdin.write_all(content.as_bytes()).unwrap();
        drop(stdin);
        assert!(writer.wait().unwrap().success());
    }
}
