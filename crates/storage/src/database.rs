//! Opening `SQLite` files the same way everywhere.

use crate::private_files::{self, describe, ensure_file};
use rusqlite::{Connection, ErrorCode, TransactionBehavior};
use solstice_application::ports::storage::StorageError;
use std::path::Path;
use std::time::Duration;

/// Opens or creates a private database and brings it to the last schema.
///
/// `migrations` are SQL scripts; the version of a database is the number of scripts it went
/// through.
pub(crate) fn open(path: &Path, migrations: &[&str]) -> Result<Connection, StorageError> {
    // SQLite gives its journals the permissions of the main file.
    drop(ensure_file(path)?);
    let connection = Connection::open(path).map_err(|error| failure(path, &error))?;
    prepare(connection, migrations).map_err(|problem| problem.describe(path))
}

/// Like [`open`], but a damaged file is set aside and replaced by an empty one.
pub(crate) fn open_or_replace(
    path: &Path,
    migrations: &[&str],
) -> Result<Connection, StorageError> {
    match open(path, migrations) {
        Err(StorageError::Damaged(_)) => {
            set_aside(path, "damaged");
            open(path, migrations)
        }
        result => result,
    }
}

/// Renames a closed database that cannot be used, with its journals: they must not be applied to the
/// one that takes its place.
pub(crate) fn set_aside(path: &Path, reason: &str) {
    for suffix in ["", "-wal", "-shm"] {
        private_files::set_aside(&with_journal(path, suffix), reason);
    }
}

pub(crate) fn open_in_memory(migrations: &[&str]) -> Result<Connection, StorageError> {
    let path = Path::new("memory");
    let connection = Connection::open_in_memory().map_err(|error| failure(path, &error))?;
    prepare(connection, migrations).map_err(|problem| problem.describe(path))
}

enum Problem {
    TooRecent,
    Sqlite(rusqlite::Error),
}

impl From<rusqlite::Error> for Problem {
    fn from(error: rusqlite::Error) -> Self {
        Self::Sqlite(error)
    }
}

impl Problem {
    fn describe(&self, path: &Path) -> StorageError {
        match self {
            Self::TooRecent => StorageError::TooRecent(name(path)),
            Self::Sqlite(error) => failure(path, error),
        }
    }
}

fn prepare(mut connection: Connection, migrations: &[&str]) -> Result<Connection, Problem> {
    connection.busy_timeout(Duration::from_secs(5))?;
    connection.pragma_update(None, "journal_mode", "wal")?;
    // With a write-ahead log this can lose the last transactions in a power cut, never more.
    connection.pragma_update(None, "synchronous", "normal")?;
    connection.pragma_update(None, "foreign_keys", true)?;
    // Deleted history must not remain readable in the file.
    connection.pragma_update(None, "secure_delete", true)?;
    connection.set_prepared_statement_cache_capacity(64);

    let transaction = connection.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let version: u32 = transaction.pragma_query_value(None, "user_version", |row| row.get(0))?;
    let Some(missing) = migrations.get(version as usize..) else {
        return Err(Problem::TooRecent);
    };
    for script in missing {
        transaction.execute_batch(script)?;
    }
    transaction.pragma_update(None, "user_version", migrations.len() as u32)?;
    transaction.commit()?;
    Ok(connection)
}

/// Empties the write-ahead log, which still holds what was just deleted or replaced.
pub(crate) fn scrub_journal(connection: &Connection) -> rusqlite::Result<()> {
    let busy: bool =
        connection.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |row| row.get(0))?;
    if busy {
        tracing::warn!("a journal still holds what was deleted: another thread is reading");
    }
    Ok(())
}

pub(crate) fn failure(path: &Path, error: &rusqlite::Error) -> StorageError {
    match error.sqlite_error_code() {
        Some(ErrorCode::DatabaseCorrupt | ErrorCode::NotADatabase) => {
            StorageError::Damaged(name(path))
        }
        Some(ErrorCode::DiskFull) => StorageError::DiskFull,
        Some(ErrorCode::PermissionDenied | ErrorCode::ReadOnly | ErrorCode::CannotOpen) => {
            StorageError::AccessDenied(name(path))
        }
        _ => describe(path, &std::io::Error::other(error.to_string())),
    }
}

fn name(path: &Path) -> String {
    path.file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned()
}

pub(crate) fn with_journal(path: &Path, suffix: &str) -> std::path::PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    name.into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::private_files::with_suffix;
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    const FIRST: &str = "CREATE TABLE words (word TEXT) STRICT; INSERT INTO words VALUES ('a');";
    const SECOND: &str = "INSERT INTO words SELECT word || 'b' FROM words;";

    fn words(connection: &Connection) -> Vec<String> {
        let mut statement = connection.prepare("SELECT word FROM words").unwrap();
        let rows = statement.query_map([], |row| row.get(0)).unwrap();
        rows.map(Result::unwrap).collect()
    }

    #[test]
    fn a_database_goes_through_each_script_once() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("words.db");
        drop(open(&path, &[FIRST]).unwrap());
        drop(open(&path, &[FIRST, SECOND]).unwrap());
        let connection = open(&path, &[FIRST, SECOND]).unwrap();
        assert_eq!(words(&connection), ["a", "ab"]);
    }

    #[test]
    fn a_script_that_fails_leaves_the_database_as_it_was() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("words.db");
        drop(open(&path, &[FIRST]).unwrap());
        assert!(open(&path, &[FIRST, SECOND, "nonsense"]).is_err());
        assert_eq!(words(&open(&path, &[FIRST]).unwrap()), ["a"]);
    }

    #[test]
    fn a_database_from_a_newer_version_is_refused_and_untouched() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("words.db");
        drop(open(&path, &[FIRST, SECOND]).unwrap());
        assert_eq!(
            open_or_replace(&path, &[FIRST]).err(),
            Some(StorageError::TooRecent("words.db".into()))
        );
        assert_eq!(words(&open(&path, &[FIRST, SECOND]).unwrap()).len(), 2);
    }

    #[test]
    fn a_damaged_database_can_be_replaced_and_is_kept_aside() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("words.db");
        fs::write(&path, vec![b'x'; 8192]).unwrap();
        assert_eq!(
            open(&path, &[FIRST]).err(),
            Some(StorageError::Damaged("words.db".into()))
        );
        assert_eq!(words(&open_or_replace(&path, &[FIRST]).unwrap()), ["a"]);
        assert!(with_suffix(&path, "damaged").exists());
    }

    #[test]
    fn the_database_and_its_journal_are_private() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("words.db");
        let _open = open(&path, &[FIRST]).unwrap();
        for file in [path.clone(), with_journal(&path, "-wal")] {
            let mode = fs::metadata(file).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
        }
    }
}
