//! Two processes writing the same files would destroy each other's work.

use crate::private_files::{describe, ensure_file};
use solstice_application::ports::storage::StorageError;
use std::fs::{File, TryLockError};
use std::path::Path;

/// Exclusive use of a data directory, until dropped. The system releases it if we crash.
#[derive(Debug)]
pub struct InstanceLock {
    _file: File,
}

impl InstanceLock {
    /// `None` when another process already uses this directory.
    pub fn acquire(directory: &Path) -> Result<Option<Self>, StorageError> {
        let path = directory.join("lock");
        let file = ensure_file(&path)?;
        match file.try_lock() {
            Ok(()) => Ok(Some(Self { _file: file })),
            Err(TryLockError::WouldBlock) => Ok(None),
            Err(TryLockError::Error(error)) => Err(describe(&path, &error)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_one_instance_uses_a_directory() {
        let directory = tempfile::tempdir().unwrap();
        let first = InstanceLock::acquire(directory.path()).unwrap();
        assert!(first.is_some());
        assert!(InstanceLock::acquire(directory.path()).unwrap().is_none());
    }

    #[test]
    fn the_directory_is_free_again_once_the_lock_is_dropped() {
        let directory = tempfile::tempdir().unwrap();
        drop(InstanceLock::acquire(directory.path()).unwrap());
        assert!(InstanceLock::acquire(directory.path()).unwrap().is_some());
    }

    #[test]
    fn a_missing_directory_is_an_error_not_a_running_instance() {
        let directory = tempfile::tempdir().unwrap();
        assert!(InstanceLock::acquire(&directory.path().join("missing")).is_err());
    }
}
