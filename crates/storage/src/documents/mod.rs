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
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

enum Change {
    /// The value is encoded on the writing thread too: a large workspace takes a while.
    Save(Box<dyn FnOnce(&DocumentFiles) -> Encoded + Send>),
    /// Already encoded: it could not be written the first time.
    Write(Vec<u8>),
    Delete,
}

#[derive(Default)]
struct Queue {
    /// At most one change per document: a newer one replaces it.
    pending: BTreeMap<DocumentKey, Change>,
    /// Documents whose backup must not outlive their next change.
    forgetting: BTreeSet<DocumentKey>,
    /// Changes the disk refused, waiting for another attempt. Never about a document that has a
    /// newer change pending.
    stuck: BTreeMap<DocumentKey, Change>,
    /// Documents that failed since they were last written: each one is reported once.
    failing: BTreeSet<DocumentKey>,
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

    /// The documents that began to fail since the last call, without waiting for the saves under
    /// way.
    pub fn failures(&self) -> Vec<SaveFailure> {
        std::mem::take(&mut self.queue.lock().failures)
    }

    /// Writes again what the disk refused: it may have room by now, and the user may never touch
    /// these documents again. Does not wait.
    pub fn retry(&self) {
        let mut queue = self.queue.lock();
        let stuck = std::mem::take(&mut queue.stuck);
        let again: BTreeSet<_> = stuck.keys().chain(&queue.forgetting).copied().collect();
        queue.pending.extend(stuck);
        drop(queue);
        for key in again {
            self.submit(key);
        }
    }

    /// Whether boards that could not be read are kept next to the others. What they refer to must
    /// be kept too.
    pub fn has_boards_aside(&self) -> Result<bool, StorageError> {
        self.writer.flush();
        self.files.has_boards_aside()
    }

    fn enqueue(&self, key: DocumentKey, change: Change) {
        let mut queue = self.queue.lock();
        queue.stuck.remove(&key);
        let is_on_its_way = queue.pending.insert(key, change).is_some();
        drop(queue);
        // The job already submitted will pick up the new value.
        if !is_on_its_way {
            self.submit(key);
        }
    }

    fn submit(&self, key: DocumentKey) {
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

    fn forget_previous(&self, key: DocumentKey) {
        self.queue.lock().forgetting.insert(key);
        self.submit(key);
    }

    fn keys(&self) -> Result<Vec<DocumentKey>, StorageError> {
        self.writer.flush();
        self.files.keys()
    }

    fn flush(&self) -> Vec<SaveFailure> {
        self.retry();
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
        let change = self.lock().pending.remove(&key);
        let done = change.is_none_or(|change| self.perform(key, change, files));
        if done && self.lock().forgetting.remove(&key) {
            if let Err(error) = files.forget_previous(key) {
                tracing::error!(?key, %error, "a backup still holds what was erased");
                self.lock().forgetting.insert(key);
            }
        }
    }

    /// Whether the change is on the disk.
    fn perform(&self, key: DocumentKey, change: Change, files: &DocumentFiles) -> bool {
        let bytes = match change {
            Change::Save(encode) => encode(files).map(Some),
            Change::Write(bytes) => Ok(Some(bytes)),
            Change::Delete => Ok(None),
        };
        let (result, again) = match bytes {
            Ok(Some(bytes)) => (files.write(key, &bytes), Some(Change::Write(bytes))),
            Ok(None) => (files.delete(key), Some(Change::Delete)),
            // Trying again would change nothing.
            Err(error) => (Err(error), None),
        };
        let mut queue = self.lock();
        let Err(error) = result else {
            queue.failing.remove(&key);
            return true;
        };
        if let Some(again) = again
            && !queue.pending.contains_key(&key)
        {
            queue.stuck.insert(key, again);
        }
        if queue.failing.insert(key) {
            tracing::error!(?key, %error, "a document was not saved");
            queue.failures.push(SaveFailure { key, error });
        }
        false
    }
}
