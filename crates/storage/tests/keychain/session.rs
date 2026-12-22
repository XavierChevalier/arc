//! A message bus that nobody else uses, and that starts nothing by itself: the keyring of whoever
//! runs the tests is left alone.

use std::env;
use std::fs;
use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use tempfile::TempDir;

/// Tells a test that it runs in a session of its own.
const MARK: &str = "SOLSTICE_TEST_SESSION";

struct Bus {
    daemon: Child,
    address: String,
    _directory: TempDir,
}

impl Bus {
    /// `None` on machines without D-Bus, where the test has nothing to say.
    fn start() -> Option<Self> {
        let directory = tempfile::tempdir().ok()?;
        let place = directory.path().display();
        let settings = format!(
            r#"<!DOCTYPE busconfig PUBLIC "-//freedesktop//DTD D-Bus Bus Configuration 1.0//EN"
              "http://www.freedesktop.org/standards/dbus/1.0/busconfig.dtd">
            <busconfig>
              <type>session</type>
              <listen>unix:tmpdir={place}</listen>
              <policy context="default">
                <allow send_destination="*" eavesdrop="true"/>
                <allow eavesdrop="true"/>
                <allow own="*"/>
              </policy>
            </busconfig>"#
        );
        let file = directory.path().join("bus.conf");
        fs::write(&file, settings).ok()?;
        let mut daemon = Command::new("dbus-daemon")
            .arg("--config-file")
            .arg(file)
            .args(["--nofork", "--nopidfile", "--print-address"])
            .stdout(Stdio::piped())
            // It complains of limits that it may not raise.
            .stderr(Stdio::null())
            .spawn()
            .ok()?;
        let mut address = String::new();
        // Written once the bus is ready.
        BufReader::new(daemon.stdout.take()?)
            .read_line(&mut address)
            .ok()?;
        Some(Self {
            daemon,
            address: address.trim().into(),
            _directory: directory,
        })
    }

    /// Runs a test of this program again, in a process that sees only this bus.
    fn run(&self, test: &str) {
        let output = Command::new(env::current_exe().unwrap())
            .args([test, "--exact", "--nocapture"])
            .env("DBUS_SESSION_BUS_ADDRESS", &self.address)
            .env(MARK, "1")
            .output()
            .unwrap();
        let messages = String::from_utf8_lossy(&output.stderr);
        assert!(output.status.success(), "{messages}");
        let report = String::from_utf8_lossy(&output.stdout);
        assert!(report.contains("1 passed"), "no such test: {test}");
    }
}

impl Drop for Bus {
    fn drop(&mut self) {
        let _ = self.daemon.kill();
        let _ = self.daemon.wait();
    }
}

/// Runs the body of the test of this name in a session of its own: the bus is found through the
/// environment, which belongs to a whole process.
pub(crate) fn apart(test: &str, body: impl FnOnce()) {
    if env::var_os(MARK).is_some() {
        body();
    } else if let Some(bus) = Bus::start() {
        bus.run(test);
    }
}
