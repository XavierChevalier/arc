//! Work handed over to the thread Chromium lives on.

use crate::locks::lock;
use cef::{ImplTask, Task, ThreadId, WrapTask, post_delayed_task, post_task, rc::Rc, wrap_task};
use std::sync::{Arc, Mutex};
use std::time::Duration;

type Work = Arc<Mutex<Option<Box<dyn FnOnce() + Send>>>>;

/// Runs `work` during one of the next pumps. May be called from any thread.
pub(crate) fn on_ui_thread(work: impl FnOnce() + Send + 'static) {
    let mut errand = Errand::new(Arc::new(Mutex::new(Some(Box::new(work)))));
    // Refused once Chromium stops: there is nobody left to do it for.
    let _ = post_task(ThreadId::UI, Some(&mut errand));
}

/// Runs `work` after `delay`. May be called from any thread.
pub(crate) fn later_on_ui_thread(delay: Duration, work: impl FnOnce() + Send + 'static) {
    let mut errand = Errand::new(Arc::new(Mutex::new(Some(Box::new(work)))));
    let delay = i64::try_from(delay.as_millis()).unwrap_or(i64::MAX);
    let _ = post_delayed_task(ThreadId::UI, Some(&mut errand), delay);
}

wrap_task! {
    struct Errand {
        work: Work,
    }

    impl Task {
        fn execute(&self) {
            let work = lock(&self.work).take();
            if let Some(work) = work {
                work();
            }
        }
    }
}
