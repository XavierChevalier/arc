//! Images of boards, one file per content.

use crate::private_files::{create_directory, describe, read, remove_if_present, write_atomically};
use sha2::{Digest, Sha256};
use solstice_application::ports::storage::{Assets, StorageError};
use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::fs;
use std::path::PathBuf;

/// Files named after the SHA-256 of what they hold.
#[derive(Clone, Debug)]
pub struct FileAssets {
    directory: PathBuf,
}

impl FileAssets {
    pub fn open(directory: impl Into<PathBuf>) -> Result<Self, StorageError> {
        let directory = directory.into();
        create_directory(&directory)?;
        Ok(Self { directory })
    }
}

impl Assets for FileAssets {
    fn store(&self, bytes: &[u8]) -> Result<String, StorageError> {
        let name = fingerprint(bytes);
        let path = self.directory.join(&name);
        if !path.exists() {
            write_atomically(&path, bytes)?;
        }
        Ok(name)
    }

    fn load(&self, name: &str) -> Result<Option<Vec<u8>>, StorageError> {
        // Boards are files, and files get edited or shared: a name must not lead elsewhere.
        if !is_fingerprint(name) {
            return Ok(None);
        }
        let Some(bytes) = read(&self.directory.join(name))? else {
            return Ok(None);
        };
        if fingerprint(&bytes) != name {
            return Err(StorageError::Damaged(name.into()));
        }
        Ok(Some(bytes))
    }

    fn keep_only(&self, used: &BTreeSet<String>) -> Result<(), StorageError> {
        let entries = fs::read_dir(&self.directory).map_err(|e| describe(&self.directory, &e))?;
        for entry in entries {
            let entry = entry.map_err(|e| describe(&self.directory, &e))?;
            let name = entry.file_name().to_string_lossy().into_owned();
            if is_fingerprint(&name) && !used.contains(&name) {
                remove_if_present(&entry.path())?;
            }
        }
        Ok(())
    }
}

/// SHA-256 in hexadecimal.
pub(crate) fn fingerprint(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .fold(String::with_capacity(64), |mut text, byte| {
            // Writing to a string cannot fail.
            let _ = write!(text, "{byte:02x}");
            text
        })
}

fn is_fingerprint(name: &str) -> bool {
    name.len() == 64 && name.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assets() -> (tempfile::TempDir, FileAssets) {
        let directory = tempfile::tempdir().unwrap();
        let assets = FileAssets::open(directory.path().join("assets")).unwrap();
        (directory, assets)
    }

    #[test]
    fn an_image_comes_back_by_its_name() {
        let (_directory, assets) = assets();
        let name = assets.store(b"image").unwrap();
        assert_eq!(assets.load(&name).unwrap().as_deref(), Some(&b"image"[..]));
    }

    #[test]
    fn the_same_image_is_kept_once() {
        let (directory, assets) = assets();
        assert_eq!(assets.store(b"image"), assets.store(b"image"));
        let files = fs::read_dir(directory.path().join("assets")).unwrap();
        assert_eq!(files.count(), 1);
    }

    #[test]
    fn a_name_cannot_lead_out_of_the_directory() {
        let (directory, assets) = assets();
        fs::write(directory.path().join("secret"), b"secret").unwrap();
        assert_eq!(assets.load("../secret").unwrap(), None);
    }

    #[test]
    fn an_altered_image_is_reported() {
        let (directory, assets) = assets();
        let name = assets.store(b"image").unwrap();
        fs::write(directory.path().join("assets").join(&name), b"other").unwrap();
        assert_eq!(assets.load(&name), Err(StorageError::Damaged(name.clone())));
    }

    #[test]
    fn images_no_board_uses_are_deleted() {
        let (_directory, assets) = assets();
        let used = assets.store(b"used").unwrap();
        let unused = assets.store(b"unused").unwrap();
        assets.keep_only(&BTreeSet::from([used.clone()])).unwrap();
        assert!(assets.load(&used).unwrap().is_some());
        assert_eq!(assets.load(&unused).unwrap(), None);
    }
}
