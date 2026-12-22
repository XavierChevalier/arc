//! Files only the user can read, replaced as a whole or not at all.

use solstice_application::ports::storage::StorageError;
use std::fs::{self, DirBuilder, File, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

const PRIVATE_FILE: u32 = 0o600;
const PRIVATE_DIRECTORY: u32 = 0o700;

/// Creates the directory and its parents; tightens the permissions of an existing one.
pub(crate) fn create_directory(path: &Path) -> Result<(), StorageError> {
    DirBuilder::new()
        .recursive(true)
        .mode(PRIVATE_DIRECTORY)
        .create(path)
        .and_then(|()| fs::set_permissions(path, fs::Permissions::from_mode(PRIVATE_DIRECTORY)))
        .map_err(|error| describe(path, &error))
}

/// Creates an empty private file unless one exists.
pub(crate) fn ensure_file(path: &Path) -> Result<File, StorageError> {
    OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .mode(PRIVATE_FILE)
        .open(path)
        .map_err(|error| describe(path, &error))
}

/// After a crash or a power cut, the file holds either the old bytes or the new ones.
pub(crate) fn write_atomically(path: &Path, bytes: &[u8]) -> Result<(), StorageError> {
    let temporary = with_suffix(path, "tmp");
    write_new(&temporary, bytes)
        .and_then(|()| fs::rename(&temporary, path))
        .and_then(|()| sync_parent(path))
        .map_err(|error| {
            // A partial file would only waste space.
            let _ = fs::remove_file(&temporary);
            describe(path, &error)
        })
}

/// Makes `copy` hold what `path` holds now, without a moment where either is missing.
pub(crate) fn keep_copy(path: &Path, copy: &Path) -> Result<(), StorageError> {
    let temporary = with_suffix(copy, "tmp");
    remove_if_present(&temporary)?;
    let linked = fs::hard_link(path, &temporary)
        // Some file systems have no hard links.
        .or_else(|_| fs::copy(path, &temporary).map(|_| ()))
        .and_then(|()| fs::rename(&temporary, copy));
    // A copy that was cut short would only waste space.
    remove_if_present(&temporary)?;
    match linked {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(describe(copy, &error)),
        _ => Ok(()),
    }
}

/// Makes `copy` a file of its own with what `path` holds, unlike [`keep_copy`]: later damage to
/// one spares the other.
pub(crate) fn duplicate(path: &Path, copy: &Path) -> Result<(), StorageError> {
    read(path)?.map_or(Ok(()), |bytes| write_atomically(copy, &bytes))
}

/// `None` when the file does not exist.
pub(crate) fn read(path: &Path) -> Result<Option<Vec<u8>>, StorageError> {
    match fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(describe(path, &error)),
    }
}

pub(crate) fn remove_if_present(path: &Path) -> Result<(), StorageError> {
    match fs::remove_file(path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(describe(path, &error)),
        _ => Ok(()),
    }
}

/// Renames a file we cannot use, so that it is neither lost nor in the way. Neither is what was
/// set aside before: it may be the only good copy.
pub(crate) fn set_aside(path: &Path, reason: &str) {
    let numbered = (2..).map(|number| with_suffix(path, &format!("{reason}-{number}")));
    let mut names = std::iter::once(with_suffix(path, reason)).chain(numbered);
    let Some(aside) = names.find(|name| fs::symlink_metadata(name).is_err()) else {
        return;
    };
    match fs::rename(path, &aside) {
        Ok(()) => tracing::warn!(kept = %aside.display(), "a file was set aside"),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => tracing::warn!(%error, file = %path.display(), "cannot set a file aside"),
    }
}

/// `history.db` and `damaged` give `history.db.damaged`.
pub(crate) fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(".");
    name.push(suffix);
    PathBuf::from(name)
}

pub(crate) fn describe(path: &Path, error: &io::Error) -> StorageError {
    let name = path
        .file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned();
    match error.kind() {
        io::ErrorKind::PermissionDenied | io::ErrorKind::ReadOnlyFilesystem => {
            StorageError::AccessDenied(name)
        }
        io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded => StorageError::DiskFull,
        _ => StorageError::Failed(format!("{name}: {error}")),
    }
}

fn write_new(path: &Path, bytes: &[u8]) -> io::Result<()> {
    match fs::remove_file(path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
        _ => {}
    }
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(PRIVATE_FILE)
        .open(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}

/// The new name of a file is only durable once its directory is.
fn sync_parent(path: &Path) -> io::Result<()> {
    path.parent()
        .map_or(Ok(()), |parent| File::open(parent)?.sync_all())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mode(path: &Path) -> u32 {
        fs::metadata(path).unwrap().permissions().mode() & 0o777
    }

    #[test]
    fn written_files_are_readable_by_the_user_only() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("file");
        write_atomically(&path, b"content").unwrap();
        assert_eq!(mode(&path), 0o600);
        assert_eq!(fs::read(&path).unwrap(), b"content");
    }

    #[test]
    fn a_directory_open_to_others_is_closed() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("data");
        fs::create_dir(&path).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
        create_directory(&path).unwrap();
        assert_eq!(mode(&path), 0o700);
    }

    #[test]
    fn a_leftover_of_an_interrupted_write_does_not_disturb_the_next_one() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("file");
        fs::write(with_suffix(&path, "tmp"), b"half").unwrap();
        write_atomically(&path, b"whole").unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"whole");
        assert!(!with_suffix(&path, "tmp").exists());
    }

    #[test]
    fn a_failed_write_leaves_the_previous_content() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("file");
        write_atomically(&path, b"old").unwrap();
        // A directory in the place of the temporary file makes the write fail.
        fs::create_dir(with_suffix(&path, "tmp")).unwrap();
        assert!(write_atomically(&path, b"new").is_err());
        assert_eq!(fs::read(&path).unwrap(), b"old");
    }

    #[test]
    fn writing_does_not_follow_a_symbolic_link_planted_as_temporary_file() {
        let directory = tempfile::tempdir().unwrap();
        let victim = directory.path().join("victim");
        fs::write(&victim, b"precious").unwrap();
        let path = directory.path().join("file");
        std::os::unix::fs::symlink(&victim, with_suffix(&path, "tmp")).unwrap();
        write_atomically(&path, b"new").unwrap();
        assert_eq!(fs::read(&victim).unwrap(), b"precious");
    }

    #[test]
    fn a_copy_keeps_its_content_when_the_original_is_replaced() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("file");
        let copy = directory.path().join("copy");
        write_atomically(&path, b"one").unwrap();
        keep_copy(&path, &copy).unwrap();
        write_atomically(&path, b"two").unwrap();
        assert_eq!(fs::read(&copy).unwrap(), b"one");
    }

    /// The previous copy could be this very file, linked just before a crash.
    #[test]
    fn a_leftover_that_is_the_original_itself_does_not_empty_it() {
        let directory = tempfile::tempdir().unwrap();
        let (path, copy) = (directory.path().join("file"), directory.path().join("copy"));
        fs::write(&path, b"content").unwrap();
        fs::hard_link(&path, with_suffix(&copy, "tmp")).unwrap();
        keep_copy(&path, &copy).unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"content");
        assert_eq!(fs::read(&copy).unwrap(), b"content");
    }

    #[test]
    fn a_copy_that_cannot_be_kept_is_an_error_but_not_when_there_is_nothing_to_copy() {
        let directory = tempfile::tempdir().unwrap();
        let (path, copy) = (directory.path().join("file"), directory.path().join("copy"));
        fs::create_dir(&copy).unwrap();
        assert_eq!(keep_copy(&path, &copy), Ok(()));
        fs::write(&path, b"content").unwrap();
        assert!(keep_copy(&path, &copy).is_err());
    }

    #[test]
    fn a_file_that_cannot_be_removed_is_an_error_but_not_a_missing_one() {
        let directory = tempfile::tempdir().unwrap();
        assert_eq!(remove_if_present(&directory.path().join("none")), Ok(()));
        assert!(remove_if_present(directory.path()).is_err());
    }
}
