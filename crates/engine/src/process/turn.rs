//! One turn of Chromium's work.

use std::time::{Duration, Instant};

/// Performs the work that is due. Only on the thread that started Chromium. Tells whether the
/// desktop had something to say.
pub(crate) fn turn() -> bool {
    cef::do_message_loop_work();
    #[cfg(target_os = "linux")]
    return desktop::listen();
    #[cfg(not(target_os = "linux"))]
    return false;
}

/// The desktop talks in several steps, for the clipboard for instance, and nothing announces the
/// next one: after a word, listen closely for a while.
#[derive(Debug, Default)]
pub(crate) struct Conversation {
    until: Option<Instant>,
}

impl Conversation {
    const ATTENTION: Duration = Duration::from_millis(100);
    const PACE: Duration = Duration::from_millis(3);

    /// When to listen again, if more is expected.
    pub(crate) fn follow(&mut self, heard: bool, now: Instant) -> Option<Duration> {
        if heard {
            self.until = Some(now + Self::ATTENTION);
        }
        self.until = self.until.filter(|until| now < *until);
        self.until.map(|_| Self::PACE)
    }
}

/// On Linux, Chromium hears from the display server and the desktop through the main loop of
/// `GLib`, and leaves it to its host to run it. Without it, pasting would wait forever.
#[cfg(target_os = "linux")]
mod desktop {
    use std::ffi::{c_char, c_int, c_void};
    use std::sync::LazyLock;

    /// Messages handled at once, so that a flood cannot hold the interface.
    const AT_MOST: usize = 64;

    type Iteration = unsafe extern "C" fn(context: *mut c_void, may_block: c_int) -> c_int;

    #[expect(unsafe_code, reason = "declares a function of the C library")]
    unsafe extern "C" {
        fn dlsym(library: *mut c_void, symbol: *const c_char) -> *mut c_void;
    }

    /// Looked up rather than linked: Chromium already brings the library, and building this crate
    /// should not require its development files.
    static ITERATION: LazyLock<Option<Iteration>> = LazyLock::new(find);

    #[expect(unsafe_code, reason = "GLib is only reachable through its C interface")]
    fn find() -> Option<Iteration> {
        // SAFETY: a null library means every library of the program, and the name ends with a nul.
        let address = unsafe { dlsym(std::ptr::null_mut(), c"g_main_context_iteration".as_ptr()) };
        // SAFETY: the function has had this signature in every version of GLib 2, and an optional
        // function pointer has the size of a pointer, null being none.
        unsafe { std::mem::transmute::<*mut c_void, Option<Iteration>>(address) }
    }

    pub(super) fn listen() -> bool {
        let Some(iteration) = *ITERATION else {
            return false;
        };
        for count in 0..AT_MOST {
            #[expect(unsafe_code, reason = "GLib is only reachable through its C interface")]
            // SAFETY: a null context is the default one, owned by this thread, which is the one
            // that started Chromium. Zero means that the call never waits.
            let handled = unsafe { iteration(std::ptr::null_mut(), 0) };
            if handled == 0 {
                return count > 0;
            }
        }
        true
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn the_loop_of_the_desktop_is_found_and_never_waits() {
            assert!(ITERATION.is_some());
            listen();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_word_from_the_desktop_keeps_us_listening_for_a_while() {
        let (mut conversation, start) = (Conversation::default(), Instant::now());
        assert_eq!(conversation.follow(false, start), None);
        assert!(conversation.follow(true, start).is_some());
        assert!(
            conversation
                .follow(false, start + Conversation::PACE)
                .is_some()
        );
        let later = start + Conversation::ATTENTION;
        assert_eq!(conversation.follow(false, later), None);
        assert_eq!(
            conversation.follow(false, start),
            None,
            "a conversation does not resume"
        );
    }
}
