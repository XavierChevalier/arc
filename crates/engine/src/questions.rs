//! Questions Chromium asked and that the user has not answered yet.

use crate::devtools::Field;
use crate::locks::lock;
use crate::page::PageKey;
use cef::{
    AuthCallback, Callback, FileDialogCallback, JsdialogCallback, MediaAccessCallback,
    PermissionPromptCallback,
};
use solstice_application::ports::engine::RequestId;
use solstice_domain::permissions::PermissionKind;
use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

/// Chromium takes a callback dropped without an answer as a refusal.
#[derive(Clone)]
pub(crate) enum Question {
    Permission {
        callback: PermissionPromptCallback,
        origin: String,
        kinds: Vec<PermissionKind>,
    },
    Capture {
        callback: MediaAccessCallback,
        mask: u32,
    },
    Authentication(AuthCallback),
    Certificate(Callback),
    LeavePage(JsdialogCallback),
    Dialog(JsdialogCallback),
    Files(FileDialogCallback),
    Field(Field),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Topic {
    Permission,
    Authentication,
    Certificate,
    LeavePage,
    Dialog,
    Files,
}

impl Question {
    fn topic(&self) -> Topic {
        match self {
            Self::Permission { .. } | Self::Capture { .. } => Topic::Permission,
            Self::Authentication(_) => Topic::Authentication,
            Self::Certificate(_) => Topic::Certificate,
            Self::LeavePage(_) => Topic::LeavePage,
            Self::Dialog(_) => Topic::Dialog,
            Self::Files(_) | Self::Field(_) => Topic::Files,
        }
    }
}

#[derive(Default)]
pub(crate) struct Questions {
    last: AtomicU64,
    pending: Mutex<HashMap<RequestId, (PageKey, Question)>>,
}

impl Questions {
    pub(crate) fn ask(&self, page: PageKey, question: Question) -> RequestId {
        let request = RequestId(self.last.fetch_add(1, Ordering::Relaxed) + 1);
        lock(&self.pending).insert(request, (page, question));
        request
    }

    /// Takes the question back to answer it. An answer about something else leaves it alone.
    pub(crate) fn take(&self, request: RequestId, topic: Topic) -> Option<(PageKey, Question)> {
        let mut pending = lock(&self.pending);
        let matches = pending
            .get(&request)
            .is_some_and(|(_, question)| question.topic() == topic);
        matches.then(|| pending.remove(&request)).flatten()
    }

    /// Takes back what this page asks, to answer it.
    pub(crate) fn take_from(&self, page: PageKey, topic: Topic) -> Option<Question> {
        let mut pending = lock(&self.pending);
        let is_it =
            |(key, question): &(PageKey, Question)| *key == page && question.topic() == topic;
        let mut requests = pending.iter();
        let request = *requests.find(|(_, asked)| is_it(asked))?.0;
        pending.remove(&request).map(|(_, question)| question)
    }

    /// The page that waits for this answer.
    pub(crate) fn asker(&self, request: RequestId, topic: Topic) -> Option<PageKey> {
        let pending = lock(&self.pending);
        let (page, question) = pending.get(&request)?;
        (question.topic() == topic).then_some(*page)
    }

    /// Drops the questions of a page that `concerned` selects.
    pub(crate) fn withdraw(&self, page: PageKey, concerned: impl Fn(Topic) -> bool) {
        let mut pending = lock(&self.pending);
        let requests: Vec<RequestId> = pending
            .iter()
            .filter(|(_, (key, question))| *key == page && concerned(question.topic()))
            .map(|(request, _)| *request)
            .collect();
        let withdrawn: Vec<_> = requests
            .iter()
            .filter_map(|request| pending.remove(request))
            .collect();
        // Chromium may call back while its callbacks are released.
        drop(pending);
        drop(withdrawn);
    }
}
