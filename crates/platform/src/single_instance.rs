//! A second launch gives its addresses to the browser already running, then leaves.
//!
//! The protocol is one message, ended by closing the writing side: a line with what lets the browser
//! come to the front, empty when there is nothing, then one line per address. The answer is one
//! byte, so that the sender knows somebody read it.

use crate::addresses::received;
use crate::reporter::Reporter;
use solstice_application::ports::system::SystemEvent;
use std::fs::{self, DirBuilder};
use std::io::{self, Read, Write};
use std::net::Shutdown;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::Duration;

const SOCKET: &str = "instance.sock";
const MAX_MESSAGE: u64 = 64 * 1024;
const MAX_ADDRESSES: usize = 100;
/// A client that says nothing must not keep the others waiting.
const PATIENCE: Duration = Duration::from_secs(2);
const READ: u8 = 1;

/// Asks the running instance to open `addresses`, or to come forward when there is none. It may
/// only do so with the `invitation` this launch received.
///
/// Fails when nobody is listening. Knowing whether another instance *should* be listening is
/// the business of the lock on its data.
pub fn hand_over(
    directory: &Path,
    addresses: &[String],
    invitation: Option<&str>,
) -> io::Result<()> {
    let mut stream = UnixStream::connect(directory.join(SOCKET))?;
    stream.set_read_timeout(Some(PATIENCE))?;
    stream.set_write_timeout(Some(PATIENCE))?;
    let message = format!("{}\n{}", invitation.unwrap_or(""), addresses.join("\n"));
    stream.write_all(message.as_bytes())?;
    stream.shutdown(Shutdown::Write)?;
    stream.read_exact(&mut [0])
}

/// Receives the addresses of later launches, until dropped.
#[derive(Debug)]
pub struct InstanceListener {
    socket: PathBuf,
    stopped: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl InstanceListener {
    /// `directory` is made private if it is not. The caller holds the lock on the data of the
    /// user, so a socket found there was left by an instance that crashed.
    pub fn start(directory: &Path, reporter: Reporter) -> io::Result<Self> {
        make_private(directory)?;
        let socket = directory.join(SOCKET);
        match fs::remove_file(&socket) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
            _ => {}
        }
        let listener = UnixListener::bind(&socket)?;
        fs::set_permissions(&socket, fs::Permissions::from_mode(0o600))?;
        let stopped = Arc::new(AtomicBool::new(false));
        let stop = Arc::clone(&stopped);
        let thread = thread::Builder::new()
            .name("instance".into())
            .spawn(move || listen(&listener, &stop, &reporter))?;
        Ok(Self {
            socket,
            stopped,
            thread: Some(thread),
        })
    }
}

impl Drop for InstanceListener {
    fn drop(&mut self) {
        self.stopped.store(true, Ordering::SeqCst);
        // The thread waits for a connection: this one lets it see that it must stop.
        let woken = UnixStream::connect(&self.socket).is_ok();
        if let Some(thread) = self.thread.take().filter(|_| woken) {
            // A panic there was already reported.
            let _ = thread.join();
        }
        let _ = fs::remove_file(&self.socket);
    }
}

fn listen(listener: &UnixListener, stopped: &AtomicBool, reporter: &Reporter) {
    for stream in listener.incoming() {
        if stopped.load(Ordering::SeqCst) {
            return;
        }
        match stream.and_then(|stream| receive(&stream)) {
            Ok((invitation, addresses)) => {
                if let Some(token) = invitation {
                    reporter.invite(token);
                }
                reporter.report(SystemEvent::AddressesReceived(addresses));
            }
            Err(error) => tracing::warn!(%error, "ignored a message from another launch"),
        }
    }
}

fn receive(mut stream: &UnixStream) -> io::Result<(Option<String>, Vec<String>)> {
    stream.set_read_timeout(Some(PATIENCE))?;
    stream.set_write_timeout(Some(PATIENCE))?;
    let mut message = String::new();
    stream.take(MAX_MESSAGE + 1).read_to_string(&mut message)?;
    if message.len() as u64 > MAX_MESSAGE {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "too long"));
    }
    stream.write_all(&[READ])?;
    let mut lines = message.lines();
    let invitation = lines.next().filter(|token| !token.is_empty());
    let addresses = lines.filter_map(received).take(MAX_ADDRESSES).collect();
    Ok((invitation.map(str::to_owned), addresses))
}

/// Anybody who can write to the socket can open pages in the name of the user.
fn make_private(directory: &Path) -> io::Result<()> {
    DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(directory)?;
    // Fails when the directory belongs to somebody else, which is what we want.
    if fs::metadata(directory)?.mode() & 0o077 != 0 {
        fs::set_permissions(directory, fs::Permissions::from_mode(0o700))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reporter::testing::next;
    use std::sync::mpsc::Receiver;

    fn listen(directory: &Path) -> (InstanceListener, Receiver<SystemEvent>) {
        let (reporter, events) = Reporter::new(|| {});
        let listener = InstanceListener::start(directory, reporter).unwrap();
        (listener, events)
    }

    fn received(events: &Receiver<SystemEvent>) -> Vec<String> {
        match next(events) {
            SystemEvent::AddressesReceived(addresses) => addresses,
            other => panic!("unexpected event: {other:?}"),
        }
    }

    #[test]
    fn a_second_launch_hands_over_its_addresses() {
        let directory = tempfile::tempdir().unwrap();
        let (_listener, events) = listen(directory.path());
        let addresses = ["https://a.test/".into(), "https://b.test/é".into()];
        hand_over(directory.path(), &addresses, None).unwrap();
        assert_eq!(
            received(&events),
            ["https://a.test/", "https://b.test/%C3%A9"]
        );
    }

    #[test]
    fn a_launch_without_address_still_shows_up() {
        let directory = tempfile::tempdir().unwrap();
        let (_listener, events) = listen(directory.path());
        hand_over(directory.path(), &[], None).unwrap();
        assert!(received(&events).is_empty());
    }

    #[test]
    fn the_invitation_of_a_launch_is_there_when_its_addresses_are() {
        let directory = tempfile::tempdir().unwrap();
        let (reporter, events) = Reporter::new(|| {});
        let invitation = reporter.invitation();
        let _listener = InstanceListener::start(directory.path(), reporter).unwrap();
        let addresses = ["https://a.test/".into()];
        hand_over(directory.path(), &addresses, Some("click-1")).unwrap();
        assert_eq!(received(&events), ["https://a.test/"]);
        assert_eq!(invitation.take(), Some("click-1".into()));
        hand_over(directory.path(), &addresses, None).unwrap();
        assert_eq!(received(&events), ["https://a.test/"]);
        assert_eq!(invitation.take(), None);
    }

    #[test]
    fn dangerous_addresses_are_left_out() {
        let directory = tempfile::tempdir().unwrap();
        let (_listener, events) = listen(directory.path());
        let addresses = ["javascript:alert(1)".into(), "https://a.test/".into()];
        hand_over(directory.path(), &addresses, None).unwrap();
        assert_eq!(received(&events), ["https://a.test/"]);
    }

    #[test]
    fn an_endless_message_is_refused_and_the_next_one_read() {
        let directory = tempfile::tempdir().unwrap();
        let (_listener, events) = listen(directory.path());
        let endless = vec!["https://a.test/".to_owned(); 10_000];
        assert!(hand_over(directory.path(), &endless, None).is_err());
        hand_over(directory.path(), &["https://b.test/".into()], None).unwrap();
        assert_eq!(received(&events), ["https://b.test/"]);
    }

    #[test]
    fn nobody_listening_is_an_error() {
        let directory = tempfile::tempdir().unwrap();
        assert!(hand_over(directory.path(), &[], None).is_err());
        drop(listen(directory.path()));
        assert!(hand_over(directory.path(), &[], None).is_err());
    }

    #[test]
    fn a_socket_left_by_a_crash_is_replaced() {
        let directory = tempfile::tempdir().unwrap();
        drop(UnixListener::bind(directory.path().join(SOCKET)).unwrap());
        let (_listener, events) = listen(directory.path());
        hand_over(directory.path(), &[], None).unwrap();
        assert!(received(&events).is_empty());
    }

    #[test]
    fn other_users_cannot_reach_the_socket() {
        let root = tempfile::tempdir().unwrap();
        let directory = root.path().join("run");
        fs::create_dir(&directory).unwrap();
        fs::set_permissions(&directory, fs::Permissions::from_mode(0o755)).unwrap();
        let _listening = listen(&directory);
        assert_eq!(fs::metadata(&directory).unwrap().mode() & 0o777, 0o700);
    }
}
