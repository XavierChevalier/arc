//! Two processes writing the same files would destroy each other's work.

use crate::private_files::{describe, ensure_file};
use solstice_application::ports::storage::StorageError;
use std::fs::{self, File, TryLockError};
use std::io::{self, Write as _};
use std::path::Path;
use std::process;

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
            Ok(()) => {
                if let Err(error) = sign(&file) {
                    tracing::warn!(%error, "a later launch will not know who has the lock");
                }
                Ok(Some(Self { _file: file }))
            }
            Err(TryLockError::WouldBlock) => Ok(None),
            Err(TryLockError::Error(error)) => Err(describe(&path, &error)),
        }
    }

    /// The process that has the lock, to be asked after a refusal: otherwise it may be the last
    /// one that had it.
    pub fn owner(directory: &Path) -> Option<u32> {
        let signature = fs::read_to_string(directory.join("lock")).ok()?;
        signature.trim().parse().ok()
    }
}

fn sign(mut file: &File) -> io::Result<()> {
    // What another process wrote goes even when the disk is full.
    file.set_len(0)?;
    writeln!(file, "{}", process::id())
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
    fn whoever_is_refused_learns_which_process_has_the_directory() {
        let directory = tempfile::tempdir().unwrap();
        assert_eq!(InstanceLock::owner(directory.path()), None);
        // Left by a process that crashed, and longer than any number.
        fs::write(directory.path().join("lock"), "4294967295 and more").unwrap();
        assert_eq!(InstanceLock::owner(directory.path()), None);
        let lock = InstanceLock::acquire(directory.path()).unwrap();
        assert!(lock.is_some());
        let us = Some(std::process::id());
        assert_eq!(InstanceLock::owner(directory.path()), us);
    }

    #[test]
    fn a_missing_directory_is_an_error_not_a_running_instance() {
        let directory = tempfile::tempdir().unwrap();
        assert!(InstanceLock::acquire(&directory.path().join("missing")).is_err());
    }
}
