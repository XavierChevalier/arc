//! A thread that owns a resource and works on it in order.

use std::io;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::mpsc::{self, Sender};
use std::thread::{self, JoinHandle};

type Job<T> = Box<dyn FnOnce(&mut T) + Send>;

/// Runs jobs one after the other on a resource such as a database.
///
/// Jobs report by themselves, usually by sending an event to the main loop. Dropping the value
/// waits for the jobs already submitted: nothing is lost when the application quits.
pub struct Background<T> {
    /// `None` only while dropping.
    jobs: Option<Sender<Job<T>>>,
    thread: Option<JoinHandle<()>>,
}

impl<T> std::fmt::Debug for Background<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Background").finish_non_exhaustive()
    }
}

impl<T: Send + 'static> Background<T> {
    pub fn spawn(name: &str, mut resource: T) -> io::Result<Self> {
        let (jobs, queue) = mpsc::channel::<Job<T>>();
        let thread = thread::Builder::new().name(name.into()).spawn(move || {
            for job in queue {
                // One faulty job must not take down every later save.
                if catch_unwind(AssertUnwindSafe(|| job(&mut resource))).is_err() {
                    tracing::error!("a background job failed unexpectedly");
                }
            }
        })?;
        Ok(Self {
            jobs: Some(jobs),
            thread: Some(thread),
        })
    }

    pub fn submit(&self, job: impl FnOnce(&mut T) + Send + 'static) {
        if let Some(jobs) = &self.jobs {
            // Fails only if the thread is gone, which the loop above rules out.
            let _ = jobs.send(Box::new(job));
        }
    }

    /// Waits until every job submitted so far is done.
    pub fn flush(&self) {
        let (done, wait) = mpsc::channel::<()>();
        self.submit(move |_| drop(done));
        // Nothing is ever sent: the call returns when the job drops its end.
        let _ = wait.recv();
    }
}

impl<T> Drop for Background<T> {
    fn drop(&mut self) {
        drop(self.jobs.take());
        if let Some(thread) = self.thread.take() {
            // An error means the thread panicked, which it already reported.
            let _ = thread.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    #[test]
    fn jobs_run_in_the_order_they_were_submitted() {
        let log = Arc::new(Mutex::new(Vec::new()));
        let background = Background::spawn("test", Arc::clone(&log)).unwrap();
        for number in 0..50 {
            background.submit(move |log| log.lock().unwrap().push(number));
        }
        background.flush();
        assert_eq!(*log.lock().unwrap(), (0..50).collect::<Vec<_>>());
    }

    #[test]
    fn dropping_waits_for_the_submitted_jobs() {
        let log = Arc::new(Mutex::new(Vec::new()));
        let background = Background::spawn("test", Arc::clone(&log)).unwrap();
        for number in 0..50 {
            background.submit(move |log| log.lock().unwrap().push(number));
        }
        drop(background);
        assert_eq!(log.lock().unwrap().len(), 50);
    }

    #[test]
    fn a_job_that_panics_does_not_stop_the_next_ones() {
        let log = Arc::new(Mutex::new(Vec::new()));
        let background = Background::spawn("test", Arc::clone(&log)).unwrap();
        background.submit(|_| panic!("expected by the test"));
        background.submit(|log| log.lock().unwrap().push(1));
        background.flush();
        assert_eq!(*log.lock().unwrap(), [1]);
    }
}
