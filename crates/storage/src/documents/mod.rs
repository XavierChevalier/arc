//! Whole values kept as JSON files, written on a thread of their own.

mod files;
mod migrations;

pub use migrations::{Migration, Migrations};

use crate::background::Background;
use files::{DocumentFiles, Encoded};
use serde::Serialize;
use serde::de::DeserializeOwned;
use solstice_application::ports::storage::{
    DocumentKey, Documents, Loaded, SaveFailure, StorageError,
};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// The value is encoded on the writing thread too: a large workspace takes a while.
enum Change {
    Save(Box<dyn FnOnce(&DocumentFiles) -> Encoded + Send>),
    Delete,
}

#[derive(Default)]
struct Queue {
    /// At most one change per document: a newer one replaces it.
    pending: BTreeMap<DocumentKey, Change>,
    failures: Vec<SaveFailure>,
}

/// Dropping it writes what is still queued.
#[derive(Debug)]
pub struct JsonDocuments {
    files: DocumentFiles,
    queue: SharedQueue,
    writer: Background<DocumentFiles>,
}

impl JsonDocuments {
    pub fn open(
        directory: impl Into<PathBuf>,
        migrations: Migrations,
    ) -> Result<Self, StorageError> {
        let files = DocumentFiles::open(directory.into(), migrations)?;
        let writer = Background::spawn("documents", files.clone())
            .map_err(|error| StorageError::Failed(error.to_string()))?;
        Ok(Self {
            files,
            queue: SharedQueue::default(),
            writer,
        })
    }

    /// The saves that failed since the last call, without waiting for those under way.
    pub fn failures(&self) -> Vec<SaveFailure> {
        std::mem::take(&mut self.queue.lock().failures)
    }

    fn enqueue(&self, key: DocumentKey, change: Change) {
        if self.queue.lock().pending.insert(key, change).is_some() {
            // A job is already on its way and will pick up the new value.
            return;
        }
        let queue = self.queue.clone();
        self.writer.submit(move |files| queue.apply(key, files));
    }
}

impl Documents for JsonDocuments {
    fn load<T: DeserializeOwned>(
        &self,
        key: DocumentKey,
    ) -> Result<Option<Loaded<T>>, StorageError> {
        // A document must read as it was last saved.
        self.writer.flush();
        self.files.read(key)
    }

    fn save<T: Serialize + Send + 'static>(&self, key: DocumentKey, value: T) {
        let encode = move |files: &DocumentFiles| files.encode(key, &value);
        self.enqueue(key, Change::Save(Box::new(encode)));
    }

    fn delete(&self, key: DocumentKey) {
        self.enqueue(key, Change::Delete);
    }

    fn keys(&self) -> Result<Vec<DocumentKey>, StorageError> {
        self.writer.flush();
        self.files.keys()
    }

    fn flush(&self) -> Vec<SaveFailure> {
        self.writer.flush();
        self.failures()
    }
}

#[derive(Clone, Default)]
struct SharedQueue(Arc<Mutex<Queue>>);

impl std::fmt::Debug for SharedQueue {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let queue = self.lock();
        f.debug_struct("Queue")
            .field("pending", &queue.pending.keys())
            .field("failures", &queue.failures)
            .finish()
    }
}

impl SharedQueue {
    fn lock(&self) -> MutexGuard<'_, Queue> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn apply(&self, key: DocumentKey, files: &DocumentFiles) {
        // The lock is released before the slow part.
        let Some(change) = self.lock().pending.remove(&key) else {
            return;
        };
        let result = match change {
            Change::Save(encode) => encode(files).and_then(|bytes| files.write(key, &bytes)),
            Change::Delete => files.delete(key),
        };
        if let Err(error) = result {
            tracing::error!(?key, %error, "a document was not saved");
            self.lock().failures.push(SaveFailure { key, error });
        }
    }
}
