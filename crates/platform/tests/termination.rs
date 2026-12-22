//! In a process of its own: who listens to signals is a matter of the whole process.

#![expect(unsafe_code, reason = "to listen as a library written in C does")]

use solstice_platform::TerminationWatcher;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc;
use std::time::Duration;

const ORDERS: [i32; 4] = [libc::SIGTERM, libc::SIGHUP, libc::SIGINT, libc::SIGQUIT];

static HEARD_BY_THE_LIBRARY: AtomicU32 = AtomicU32::new(0);

extern "C" fn library(_signal: libc::c_int) {
    HEARD_BY_THE_LIBRARY.fetch_add(1, Ordering::SeqCst);
}

/// Chromium listens as well, and would end the program before everything is saved.
#[test]
fn polite_orders_to_end_are_heard_by_the_program_alone() {
    let listener = library as extern "C" fn(libc::c_int) as libc::sighandler_t;
    for signal in ORDERS {
        // SAFETY: the function only adds to an atomic number, which a signal may interrupt.
        unsafe { libc::signal(signal, listener) };
    }
    let (sender, orders) = mpsc::channel();
    let _watcher = TerminationWatcher::new(move || sender.send(()).unwrap()).unwrap();
    for signal in ORDERS {
        // SAFETY: takes a number and touches no memory of ours.
        unsafe { libc::raise(signal) };
        orders.recv_timeout(Duration::from_secs(20)).unwrap();
    }
    assert_eq!(HEARD_BY_THE_LIBRARY.load(Ordering::SeqCst), 0);
}
