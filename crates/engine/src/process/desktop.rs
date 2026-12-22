//! What the display server and the desktop say to Chromium.
//!
//! On Linux it hears them through the main loop of `GLib`, and leaves it to its host to run it.
//! Without it, pasting would wait forever. The loop of our host is another one: rather than ask
//! `GLib` again and again whether something came, a thread sleeps on what it listens to, and wakes
//! the host up.

use crate::engine::options::Wake;
use crate::locks::lock;
use std::ffi::{CStr, c_char, c_int, c_void};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::thread;
use std::time::Duration;

/// Messages handled at once, so that a flood cannot hold the interface.
const AT_MOST: usize = 64;
/// How long the thread sleeps before it looks again at what there is to listen to.
const NAP: c_int = 1_000;
/// Something that says it is ready but gives nothing would wake the host up without end: it is
/// believed less and less often.
const DOUBT: Duration = Duration::from_millis(1);
const MOST_DOUBT: u32 = 9;

type Context = *mut c_void;

#[expect(unsafe_code, reason = "declares a function of the C library")]
unsafe extern "C" {
    fn dlsym(library: *mut c_void, symbol: *const c_char) -> *mut c_void;
}

/// Looked up rather than linked: Chromium already brings the library, and building this crate
/// should not require its development files.
#[derive(Clone, Copy)]
struct Glib {
    default: unsafe extern "C" fn() -> Context,
    iteration: unsafe extern "C" fn(Context, may_block: c_int) -> c_int,
    acquire: unsafe extern "C" fn(Context) -> c_int,
    release: unsafe extern "C" fn(Context),
    prepare: unsafe extern "C" fn(Context, priority: *mut c_int) -> c_int,
    query: unsafe extern "C" fn(
        Context,
        priority: c_int,
        timeout: *mut c_int,
        sources: *mut libc::pollfd,
        room: c_int,
    ) -> c_int,
}

impl Glib {
    fn find() -> Option<Self> {
        #[expect(unsafe_code, reason = "GLib is only reachable through its C interface")]
        // SAFETY: these functions have had these signatures in every version of GLib 2, and an
        // optional function pointer has the size of a pointer, null being none. `GPollFD` is laid
        // out as `pollfd`, which its documentation promises.
        unsafe {
            Some(Self {
                default: std::mem::transmute::<*mut c_void, Option<_>>(symbol(
                    c"g_main_context_default",
                ))?,
                iteration: std::mem::transmute::<*mut c_void, Option<_>>(symbol(
                    c"g_main_context_iteration",
                ))?,
                acquire: std::mem::transmute::<*mut c_void, Option<_>>(symbol(
                    c"g_main_context_acquire",
                ))?,
                release: std::mem::transmute::<*mut c_void, Option<_>>(symbol(
                    c"g_main_context_release",
                ))?,
                prepare: std::mem::transmute::<*mut c_void, Option<_>>(symbol(
                    c"g_main_context_prepare",
                ))?,
                query: std::mem::transmute::<*mut c_void, Option<_>>(symbol(
                    c"g_main_context_query",
                ))?,
            })
        }
    }

    /// Handles what came. Returns whether there was something.
    fn listen(&self) -> bool {
        for count in 0..AT_MOST {
            #[expect(unsafe_code, reason = "GLib is only reachable through its C interface")]
            // SAFETY: a null context is the default one, owned by this thread, which is the one
            // that started Chromium. Zero means that the call never waits.
            let handled = unsafe { (self.iteration)(std::ptr::null_mut(), 0) };
            if handled == 0 {
                return count > 0;
            }
        }
        true
    }

    /// What to listen to. The timers of `GLib` are left to the regular turn of the host: nobody
    /// here counts on them, and Chromium always says that it is time.
    fn sources(&self) -> Vec<libc::pollfd> {
        let nothing = libc::pollfd {
            fd: -1,
            events: 0,
            revents: 0,
        };
        let mut sources = vec![nothing; 16];
        #[expect(unsafe_code, reason = "GLib is only reachable through its C interface")]
        // SAFETY: this thread owns the default context, which lives as long as the process, and
        // acquires it for the time of these calls as they require. `query` writes at most as many
        // sources as there is room for, and returns how many there are.
        unsafe {
            let context = (self.default)();
            if (self.acquire)(context) == 0 {
                return Vec::new();
            }
            let (mut priority, mut timeout) = (0, 0);
            (self.prepare)(context, &raw mut priority);
            loop {
                let room = c_int::try_from(sources.len()).unwrap_or(c_int::MAX);
                let list = sources.as_mut_ptr();
                let count = (self.query)(context, c_int::MAX, &raw mut timeout, list, room);
                let count = usize::try_from(count).unwrap_or(0);
                let fits = count <= sources.len();
                sources.resize(count, nothing);
                if fits {
                    break;
                }
            }
            (self.release)(context);
        }
        sources
    }
}

fn symbol(name: &CStr) -> *mut c_void {
    #[expect(unsafe_code, reason = "GLib is only reachable through its C interface")]
    // SAFETY: a null library means every library of the program, and the name ends with a nul.
    unsafe {
        dlsym(std::ptr::null_mut(), name.as_ptr())
    }
}

/// What the thread listens to.
#[derive(Default)]
struct Watch {
    sources: Vec<libc::pollfd>,
    /// Off from the moment something came until it is handled.
    is_on: bool,
    /// How many times in a row the host was woken up for nothing.
    in_vain: u32,
}

#[derive(Default)]
struct Post {
    watch: Mutex<Watch>,
    changed: Condvar,
}

/// Runs the main loop of `GLib`, when it has something to do.
pub(crate) struct Desktop {
    glib: Option<Glib>,
    post: Arc<Post>,
}

impl Desktop {
    /// `wake` is called when the desktop has something to say.
    pub(crate) fn new(wake: Wake) -> Self {
        let post = Arc::new(Post::default());
        let sentry = Arc::clone(&post);
        let thread = thread::Builder::new().name("desktop".into());
        // It has nothing to finish: it leaves with the process.
        let started = thread.spawn(move || sentry.stand(&wake));
        if let Err(error) = started {
            tracing::error!(%error, "the desktop will be heard late");
        }
        Self {
            glib: Glib::find(),
            post,
        }
    }

    /// Handles what the desktop said, then has the host woken up at its next word.
    pub(crate) fn listen(&self) {
        let Some(glib) = &self.glib else { return };
        let heard = glib.listen();
        let sources = glib.sources();
        let mut watch = lock(&self.post.watch);
        if heard {
            watch.in_vain = 0;
        } else if !watch.is_on {
            watch.in_vain = (watch.in_vain + 1).min(MOST_DOUBT);
        }
        watch.sources = sources;
        watch.is_on = true;
        self.post.changed.notify_one();
    }
}

impl Post {
    fn stand(&self, wake: &Wake) {
        loop {
            let (mut sources, in_vain) = {
                let watch = lock(&self.watch);
                let watch = self.changed.wait_while(watch, |watch| !watch.is_on);
                let watch = watch.unwrap_or_else(PoisonError::into_inner);
                (watch.sources.clone(), watch.in_vain)
            };
            if in_vain > 1 {
                thread::sleep(DOUBT * (1 << in_vain));
            }
            if wait(&mut sources) {
                lock(&self.watch).is_on = false;
                wake.now();
            }
        }
    }
}

/// Sleeps until something comes, or for a while. Returns whether something came.
fn wait(sources: &mut [libc::pollfd]) -> bool {
    let count = libc::nfds_t::try_from(sources.len()).unwrap_or(0);
    #[expect(
        unsafe_code,
        reason = "the standard library cannot wait for several sources"
    )]
    // SAFETY: the pointer and the count describe the slice, exclusively borrowed for the call. A
    // source closed in the meantime is reported as such, which only wakes the host up.
    let ready = unsafe { libc::poll(sources.as_mut_ptr(), count, NAP) };
    ready > 0
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::os::fd::AsRawFd;
    use std::os::unix::net::UnixStream;

    #[test]
    fn the_loop_of_the_desktop_is_found_and_never_waits() {
        let glib = Glib::find().unwrap();
        glib.listen();
        // `GLib` always listens to its own call for attention.
        assert!(!glib.sources().is_empty());
    }

    #[test]
    fn a_word_from_the_desktop_is_noticed_and_silence_is_not() {
        let (mut desktop, host) = UnixStream::pair().unwrap();
        let mut sources = [libc::pollfd {
            fd: host.as_raw_fd(),
            events: libc::POLLIN,
            revents: 0,
        }];
        desktop.write_all(b"hello").unwrap();
        assert!(wait(&mut sources));
        assert!(!wait(&mut []));
    }
}
