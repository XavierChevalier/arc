//! Waiting for others, but not for ever.

use std::io::{self, ErrorKind, Read};
use std::os::fd::{AsFd, AsRawFd, BorrowedFd};
use std::time::{Duration, Instant};

/// Whether something can be read before `patience` runs out.
pub(super) fn is_readable(source: BorrowedFd<'_>, patience: Duration) -> io::Result<bool> {
    let mut watched = libc::pollfd {
        fd: source.as_raw_fd(),
        events: libc::POLLIN,
        revents: 0,
    };
    // Rounded up: a wait of less than a millisecond would otherwise not wait at all.
    let millis = patience.as_millis().saturating_add(1);
    let millis = libc::c_int::try_from(millis).unwrap_or(libc::c_int::MAX);
    #[expect(
        unsafe_code,
        reason = "the standard library cannot wait for a file with a limit"
    )]
    // SAFETY: the pointer leads to one `pollfd` of ours, exclusively borrowed for the call, which
    // is the count given. The descriptor is borrowed, so it stays open meanwhile.
    let ready = unsafe { libc::poll(&raw mut watched, 1, millis) };
    match ready {
        0 => Ok(false),
        1.. => Ok(true),
        _ => match io::Error::last_os_error() {
            // Something else to do for the thread; whoever waits looks at the time again.
            error if error.kind() == ErrorKind::Interrupted => Ok(false),
            error => Err(error),
        },
    }
}

/// Reads what another application writes, until it closes its end. It has `patience` for each
/// piece, and may not send more than `most` bytes.
pub(super) fn read_all(
    mut source: impl Read + AsFd,
    patience: Duration,
    most: usize,
) -> io::Result<Vec<u8>> {
    let mut content = Vec::new();
    let mut piece = vec![0; 64 * 1024];
    let mut deadline = Instant::now() + patience;
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        if !is_readable(source.as_fd(), left)? {
            if left.is_zero() {
                return Err(ErrorKind::TimedOut.into());
            }
            continue;
        }
        let count = source.read(&mut piece)?;
        if count == 0 {
            return Ok(content);
        }
        content.extend_from_slice(&piece[..count]);
        if content.len() > most {
            return Err(ErrorKind::FileTooLarge.into());
        }
        deadline = Instant::now() + patience;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write as _;

    const LONG: Duration = Duration::from_secs(30);

    #[test]
    fn everything_is_read_until_the_other_end_closes() {
        let (reader, mut writer) = io::pipe().unwrap();
        writer.write_all(b"one").unwrap();
        writer.write_all(b", two").unwrap();
        drop(writer);
        assert_eq!(read_all(reader, LONG, 100).unwrap(), b"one, two");
    }

    #[test]
    fn who_never_finishes_is_given_up() {
        let (reader, mut writer) = io::pipe().unwrap();
        writer.write_all(b"one").unwrap();
        let read = read_all(reader, Duration::ZERO, 100);
        assert_eq!(read.unwrap_err().kind(), ErrorKind::TimedOut);
    }

    #[test]
    fn who_sends_too_much_is_given_up() {
        let (reader, mut writer) = io::pipe().unwrap();
        writer.write_all(b"one, two").unwrap();
        drop(writer);
        let read = read_all(reader, LONG, 5);
        assert_eq!(read.unwrap_err().kind(), ErrorKind::FileTooLarge);
    }
}
