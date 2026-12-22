//! The history, on its own thread.

use super::Answers;
use solstice_application::effect::HistoryRequest;
use solstice_application::event::StorageEvent;
use solstice_application::ports::storage::{History, HistoryPage, StorageError};
use solstice_storage::{Background, SqliteHistory};
use std::io;

#[derive(Debug)]
pub(crate) struct Records {
    thread: Background<SqliteHistory>,
    trouble: Option<StorageError>,
    answers: Answers,
}

impl Records {
    /// `trouble` is why the history of the user could not be opened, when this is another one that
    /// only lives in memory.
    pub(crate) fn new(
        history: SqliteHistory,
        trouble: Option<StorageError>,
        answers: Answers,
    ) -> io::Result<Self> {
        let thread = Background::spawn("history", history)?;
        Ok(Self {
            thread,
            trouble,
            answers,
        })
    }

    pub(crate) fn request(&self, request: HistoryRequest) {
        if let (Some(trouble), HistoryRequest::Delete { .. } | HistoryRequest::Import { .. }) =
            (&self.trouble, &request)
        {
            // Done in memory as well, but what the user has in mind is on the disk.
            self.answers
                .store(StorageEvent::HistoryRefused(trouble.clone()));
        }
        let answers = self.answers.clone();
        self.thread
            .submit(move |history| match perform(history, request) {
                Ok(Some(event)) => answers.store(event),
                Ok(None) => {}
                Err(error) => tracing::error!(%error, "the history could not be used"),
            });
    }
}

/// A question always gets an answer, even an empty one: somebody is waiting for it.
fn perform(
    history: &mut SqliteHistory,
    request: HistoryRequest,
) -> Result<Option<StorageEvent>, StorageError> {
    let log = |error: &StorageError| tracing::error!(%error, "the history cannot be read");
    match request {
        HistoryRequest::Record(visit) => history.record(&visit)?,
        HistoryRequest::Describe {
            profile,
            url,
            details,
        } => history.describe(profile, &url, &details)?,
        HistoryRequest::Import { profile, visits } => {
            return Ok(refusal(history.import(profile, &visits)));
        }
        HistoryRequest::Delete { profile, what } => {
            return Ok(refusal(history.delete(profile, &what)));
        }
        HistoryRequest::Search { ask, query } => {
            let page = history
                .search(&query)
                .inspect_err(log)
                .unwrap_or_else(|_| HistoryPage::default());
            return Ok(Some(StorageEvent::HistoryFound { ask, page }));
        }
        HistoryRequest::Suggest {
            ask,
            profile,
            text,
            limit,
        } => {
            let entries = history
                .suggest(profile, &text, limit)
                .inspect_err(log)
                .unwrap_or_default();
            return Ok(Some(StorageEvent::HistorySuggested { ask, entries }));
        }
    }
    Ok(None)
}

/// The user asked for it, and believes it is done unless told otherwise.
fn refusal(done: Result<(), StorageError>) -> Option<StorageEvent> {
    let error = done.err()?;
    tracing::error!(%error, "the history could not be changed");
    Some(StorageEvent::HistoryRefused(error))
}
