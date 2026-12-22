//! The message bus of the session.

use std::time::Duration;
use zbus::blocking::Connection;
use zbus::blocking::connection::Builder;

/// How to reach a bus. Connecting is left to the threads that use it: it may take time.
#[derive(Clone, Debug, Default)]
pub(super) struct Bus {
    /// The one of the session when absent.
    address: Option<String>,
}

impl Bus {
    pub(super) fn connect(&self) -> zbus::Result<Connection> {
        match &self.address {
            Some(address) => Builder::address(address.as_str())?.build(),
            None => Connection::session(),
        }
    }

    /// A connection where an answer that takes longer than this is an error.
    pub(super) fn connect_with(&self, patience: Duration) -> zbus::Result<Connection> {
        let builder = match &self.address {
            Some(address) => Builder::address(address.as_str())?,
            None => Builder::session()?,
        };
        builder.method_timeout(patience).build()
    }
}

#[cfg(test)]
pub(super) mod testing {
    use super::Bus;
    use std::io::{BufRead, BufReader};
    use std::process::{Child, Command, Stdio};

    /// A bus of its own for each test.
    pub(in crate::linux) struct PrivateBus {
        daemon: Child,
        pub(in crate::linux) bus: Bus,
    }

    impl PrivateBus {
        /// `None` on machines without D-Bus, where the test has nothing to say.
        pub(in crate::linux) fn start() -> Option<Self> {
            let mut daemon = Command::new("dbus-daemon")
                .args(["--session", "--nofork", "--nopidfile", "--print-address"])
                .stdout(Stdio::piped())
                .spawn()
                .ok()?;
            let mut address = String::new();
            BufReader::new(daemon.stdout.take()?)
                .read_line(&mut address)
                .ok()?;
            let bus = Bus {
                address: Some(address.trim().into()),
            };
            Some(Self { daemon, bus })
        }
    }

    impl Drop for PrivateBus {
        fn drop(&mut self) {
            let _ = self.daemon.kill();
            let _ = self.daemon.wait();
        }
    }
}
