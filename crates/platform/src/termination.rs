//! The end of the session of the user, or an order given in a terminal.

use signal_hook::consts::{SIGHUP, SIGINT, SIGQUIT, SIGTERM};
use signal_hook::iterator::{Handle, Signals};
use std::io;
use std::sync::Once;
use std::thread;

/// The session or the terminal closes, or somebody asks.
const ORDERS: [i32; 4] = [SIGTERM, SIGHUP, SIGINT, SIGQUIT];

/// Listens to the signals that ask a program to end, until dropped. Without it they end the
/// program at once, whatever it is writing. To be made once Chromium has started: it listens
/// too, ends the program its own way, and is not told any more.
#[derive(Debug)]
pub struct TerminationWatcher {
    signals: Handle,
}

impl TerminationWatcher {
    /// `leave` is called on another thread, as many times as we are asked.
    pub fn new(leave: impl Fn() + Send + 'static) -> io::Result<Self> {
        silence_others();
        let mut signals = Signals::new(ORDERS)?;
        let handle = signals.handle();
        thread::Builder::new()
            .name("signals".into())
            .spawn(move || signals.forever().for_each(|_| leave()))?;
        Ok(Self { signals: handle })
    }
}

/// `signal_hook` calls whoever listened before it, so nobody must be left. It takes its place
/// once for the whole process: doing this again would remove it.
#[expect(unsafe_code, reason = "the only way to forget a listener of C")]
fn silence_others() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        for signal in ORDERS {
            // SAFETY: gives a signal its usual effect, and reads or writes no memory of ours.
            unsafe { libc::signal(signal, libc::SIG_DFL) };
        }
    });
}

impl Drop for TerminationWatcher {
    fn drop(&mut self) {
        self.signals.close();
    }
}
