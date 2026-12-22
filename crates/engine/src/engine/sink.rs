//! Lends the application's picture receiver to the callbacks that run while Chromium works.

use solstice_application::ports::engine::{FrameSink, PageFrame};
use std::cell::Cell;
use std::ptr::NonNull;

type Lent = NonNull<dyn FrameSink>;

thread_local! {
    static SINK: Cell<Option<Lent>> = const { Cell::new(None) };
}

/// Takes the receiver back whatever happens, even a panic.
struct Loan;

impl Drop for Loan {
    fn drop(&mut self) {
        SINK.set(None);
    }
}

/// Runs `work` while pictures go to `sink`.
pub(crate) fn during<T>(sink: &mut dyn FrameSink, work: impl FnOnce() -> T) -> T {
    let sink = NonNull::from(sink);
    #[expect(
        unsafe_code,
        reason = "a thread-local value cannot carry the lifetime of the loan"
    )]
    // SAFETY: only the lifetime changes. `Loan` removes the pointer before this function returns,
    // while `sink` is still exclusively borrowed, and nothing else gives it away.
    let sink = unsafe { std::mem::transmute::<NonNull<dyn FrameSink + '_>, Lent>(sink) };
    let _loan = Loan;
    SINK.set(Some(sink));
    work()
}

/// Hands a picture over. Returns whether someone was there to receive it.
pub(crate) fn deliver(frame: PageFrame<'_>) -> bool {
    // Taken for the time of the call, so that two calls can never use it at once.
    let Some(mut sink) = SINK.take() else {
        return false;
    };
    #[expect(unsafe_code, reason = "see `during`")]
    // SAFETY: the pointer comes from the exclusive reference `during` holds further up this very
    // thread's stack, and it was just taken out of `SINK`, so this is the only use of it.
    unsafe {
        sink.as_mut().paint(frame);
    }
    SINK.set(Some(sink));
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use solstice_application::ports::engine::FrameLayer;
    use solstice_domain::ids::TabId;

    #[derive(Default)]
    struct Album(Vec<u32>);

    impl FrameSink for Album {
        fn paint(&mut self, frame: PageFrame<'_>) {
            self.0.push(frame.width);
        }
    }

    fn picture(width: u32) -> PageFrame<'static> {
        let layer = FrameLayer::View;
        PageFrame {
            tab: TabId(1),
            layer,
            width,
            height: 1,
            pixels: &[],
            damage: &[],
        }
    }

    #[test]
    fn pictures_reach_the_receiver_only_while_it_is_lent() {
        let mut album = Album::default();
        assert!(!deliver(picture(1)));
        during(&mut album, || {
            assert!(deliver(picture(2)));
            assert!(deliver(picture(3)));
        });
        assert!(!deliver(picture(4)));
        assert_eq!(album.0, [2, 3]);
    }
}
