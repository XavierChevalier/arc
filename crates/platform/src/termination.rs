//! The end of the session of the user, or an order given in a terminal.

use signal_hook::consts::TERM_SIGNALS;
use signal_hook::iterator::{Handle, Signals};
use std::io;
use std::thread;

/// Listens to the signals that ask a program to end, until dropped. Without it they end the
/// program at once, whatever it is writing.
#[derive(Debug)]
pub struct TerminationWatcher {
    signals: Handle,
}

impl TerminationWatcher {
    /// `leave` is called on another thread, as many times as we are asked.
    pub fn new(leave: impl Fn() + Send + 'static) -> io::Result<Self> {
        let mut signals = Signals::new(TERM_SIGNALS)?;
        let handle = signals.handle();
        thread::Builder::new()
            .name("signals".into())
            .spawn(move || signals.forever().for_each(|_| leave()))?;
        Ok(Self { signals: handle })
    }
}

impl Drop for TerminationWatcher {
    fn drop(&mut self) {
        self.signals.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reporter::testing::next;
    use std::sync::mpsc;

    #[test]
    fn a_polite_order_to_end_is_heard_instead_of_ending() {
        let (sender, orders) = mpsc::channel();
        let _watcher = TerminationWatcher::new(move || sender.send(()).unwrap()).unwrap();
        signal_hook::low_level::raise(signal_hook::consts::SIGTERM).unwrap();
        next(&orders);
    }
}
