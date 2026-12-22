//! Files that can be downloaded again.

use crate::assets::fingerprint;
use crate::private_files::{create_directory, read, write_atomically};
use solstice_application::ports::storage::{CachedFile, FileCache, StorageError};
use solstice_domain::time::Timestamp;
use std::path::PathBuf;

const HEADER: usize = size_of::<i64>();

/// Each file starts with its date, in milliseconds, followed by the content.
#[derive(Clone, Debug)]
pub struct DiskCache {
    directory: PathBuf,
}

impl DiskCache {
    pub fn open(directory: impl Into<PathBuf>) -> Result<Self, StorageError> {
        let directory = directory.into();
        create_directory(&directory)?;
        Ok(Self { directory })
    }

    /// Names are often addresses, which make poor file names.
    fn path(&self, name: &str) -> PathBuf {
        self.directory.join(fingerprint(name.as_bytes()))
    }
}

impl FileCache for DiskCache {
    fn read(&self, name: &str) -> Result<Option<CachedFile>, StorageError> {
        let Some(mut bytes) = read(&self.path(name))? else {
            return Ok(None);
        };
        let Some(date) = bytes.first_chunk::<HEADER>().copied() else {
            return Ok(None);
        };
        Ok(Some(CachedFile {
            bytes: bytes.split_off(HEADER),
            stored_at: Timestamp(i64::from_le_bytes(date)),
        }))
    }

    fn write(&self, name: &str, bytes: &[u8], at: Timestamp) -> Result<(), StorageError> {
        // The system is free to delete the cache while we run.
        create_directory(&self.directory)?;
        let content = [&at.0.to_le_bytes()[..], bytes].concat();
        write_atomically(&self.path(name), &content)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn a_file_comes_back_with_its_date() {
        let directory = tempfile::tempdir().unwrap();
        let cache = DiskCache::open(directory.path()).unwrap();
        let name = "https://example.com/lists/ads.txt";
        cache.write(name, b"||ads^", Timestamp(42)).unwrap();
        assert_eq!(
            cache.read(name).unwrap(),
            Some(CachedFile {
                bytes: b"||ads^".to_vec(),
                stored_at: Timestamp(42)
            })
        );
        assert_eq!(cache.read("other").unwrap(), None);
    }

    #[test]
    fn a_truncated_file_counts_as_missing() {
        let directory = tempfile::tempdir().unwrap();
        let cache = DiskCache::open(directory.path()).unwrap();
        cache.write("list", b"", Timestamp(1)).unwrap();
        fs::write(cache.path("list"), b"123").unwrap();
        assert_eq!(cache.read("list").unwrap(), None);
    }

    #[test]
    fn writing_works_after_the_system_emptied_the_cache() {
        let root = tempfile::tempdir().unwrap();
        let cache = DiskCache::open(root.path().join("files")).unwrap();
        fs::remove_dir_all(root.path().join("files")).unwrap();
        cache.write("list", b"x", Timestamp(1)).unwrap();
        assert!(cache.read("list").unwrap().is_some());
    }
}
