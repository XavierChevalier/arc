//! A display and a message bus that nobody else uses.

use std::env;
use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};

/// Tells tests that they run in a session of their own.
const MARK: &str = "SOLSTICE_TEST_SESSION";

/// Whether this process was started by [`Server::run`]. The desktop of whoever runs the tests is
/// left alone.
pub(crate) fn is_private() -> bool {
    env::var_os(MARK).is_some()
}

/// A program that serves a session, and the variable that leads to it.
pub(crate) struct Server {
    program: Child,
    variable: &'static str,
    pub(crate) address: String,
}

impl Server {
    /// `None` on machines without a virtual display.
    pub(crate) fn display() -> Option<Self> {
        let mut command = Command::new("Xvfb");
        command.args(["-displayfd", "1", "-screen", "0", "1280x800x24"]);
        command.args(["-nolisten", "tcp"]);
        let mut server = Self::start(command, "DISPLAY")?;
        server.address.insert(0, ':');
        Some(server)
    }

    /// `None` on machines without D-Bus.
    pub(crate) fn bus() -> Option<Self> {
        let mut command = Command::new("dbus-daemon");
        command.args(["--session", "--nofork", "--nopidfile", "--print-address"]);
        Self::start(command, "DBUS_SESSION_BUS_ADDRESS")
    }

    /// Both programs write how to reach them once they are ready.
    fn start(mut command: Command, variable: &'static str) -> Option<Self> {
        let mut program = command
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .ok()?;
        let mut address = String::new();
        BufReader::new(program.stdout.take()?)
            .read_line(&mut address)
            .ok()?;
        Some(Self {
            program,
            variable,
            address: address.trim().into(),
        })
    }

    /// Runs one of the tests marked as ignored, in a process that sees only this server.
    pub(crate) fn run(&self, test: &str) {
        let mut command = Command::new(env::current_exe().unwrap());
        for other in ["DISPLAY", "WAYLAND_DISPLAY", "WAYLAND_SOCKET"] {
            command.env_remove(other);
        }
        let output = command
            .args([test, "--exact", "--ignored", "--nocapture"])
            .env("DBUS_SESSION_BUS_ADDRESS", "disabled:")
            .env(self.variable, &self.address)
            .env(MARK, "1")
            .output()
            .unwrap();
        let messages = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "{messages}");
        let report = String::from_utf8_lossy(&output.stdout);
        assert!(report.contains("1 passed"), "no such test: {test}");
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.program.kill();
        let _ = self.program.wait();
    }
}
