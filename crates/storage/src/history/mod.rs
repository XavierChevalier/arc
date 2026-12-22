//! Visited pages and their icons, in one `SQLite` database.

mod delete;
mod favicons;
mod ranking;
mod record;
mod search;
mod text;

use crate::database;
use rusqlite::{Connection, Row, Transaction};
use solstice_application::ports::storage::{
    FaviconCache, History, HistoryDeletion, HistoryPage, HistoryQuery, PageDetails, StorageError,
    Visit,
};
use solstice_domain::ids::ProfileId;
use solstice_domain::importing::ImportedVisit;
use solstice_domain::library::HistoryEntry;
use solstice_domain::time::Timestamp;
use std::path::PathBuf;

const MIGRATIONS: [&str; 1] = [include_str!("schema.sql")];

type SqlResult<T> = rusqlite::Result<T>;

/// History is precious, but not to the point of refusing to browse without it: a damaged
/// database is set aside and replaced.
#[derive(Debug)]
pub struct SqliteHistory {
    connection: Connection,
    path: PathBuf,
}

impl SqliteHistory {
    pub fn open(path: impl Into<PathBuf>) -> Result<Self, StorageError> {
        let path = path.into();
        Ok(Self {
            connection: database::open_or_replace(&path, &MIGRATIONS)?,
            path,
        })
    }

    /// Forgotten when dropped. For tests, and for sessions that must leave no trace.
    pub fn in_memory() -> Result<Self, StorageError> {
        Ok(Self {
            connection: database::open_in_memory(&MIGRATIONS)?,
            path: "history".into(),
        })
    }

    fn read<T>(&self, work: impl FnOnce(&Connection) -> SqlResult<T>) -> Result<T, StorageError> {
        work(&self.connection).map_err(|error| database::failure(&self.path, &error))
    }

    /// All or nothing.
    fn write<T>(
        &mut self,
        work: impl FnOnce(&Transaction<'_>) -> SqlResult<T>,
    ) -> Result<T, StorageError> {
        in_transaction(&mut self.connection, work)
            .map_err(|error| database::failure(&self.path, &error))
    }
}

fn in_transaction<T>(
    connection: &mut Connection,
    work: impl FnOnce(&Transaction<'_>) -> SqlResult<T>,
) -> SqlResult<T> {
    let transaction = connection.transaction()?;
    let result = work(&transaction)?;
    transaction.commit()?;
    Ok(result)
}

impl History for SqliteHistory {
    fn record(&mut self, visit: &Visit) -> Result<(), StorageError> {
        self.write(|sql| record::record(sql, visit))
    }

    fn describe(
        &mut self,
        profile: ProfileId,
        url: &str,
        details: &PageDetails,
    ) -> Result<(), StorageError> {
        self.write(|sql| record::describe(sql, profile, url, details))
    }

    fn import(&mut self, profile: ProfileId, visits: &[ImportedVisit]) -> Result<(), StorageError> {
        self.write(|sql| {
            visits
                .iter()
                .try_for_each(|visit| record::import(sql, profile, visit))
        })
    }

    fn search(&self, query: &HistoryQuery) -> Result<HistoryPage, StorageError> {
        self.read(|sql| search::search(sql, query))
    }

    fn suggest(
        &self,
        profile: ProfileId,
        text: &str,
        limit: usize,
    ) -> Result<Vec<HistoryEntry>, StorageError> {
        self.read(|sql| search::suggest(sql, profile, text, limit))
    }

    fn delete(&mut self, profile: ProfileId, what: &HistoryDeletion) -> Result<(), StorageError> {
        self.write(|sql| delete::delete(sql, profile, what))?;
        // The write-ahead log still holds what was just deleted.
        self.read(|sql| sql.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(())))
    }
}

impl FaviconCache for SqliteHistory {
    fn favicon(&self, url: &str, now: Timestamp) -> Result<Option<Vec<u8>>, StorageError> {
        self.read(|sql| favicons::find(sql, url, now))
    }

    fn store_favicon(
        &mut self,
        url: &str,
        bytes: &[u8],
        expires_at: Timestamp,
    ) -> Result<(), StorageError> {
        self.write(|sql| favicons::store(sql, url, bytes, expires_at))
    }

    fn remove_expired_favicons(&mut self, now: Timestamp) -> Result<(), StorageError> {
        self.write(|sql| favicons::remove_expired(sql, now))
    }
}

/// `SQLite` integers are signed; ids are small enough for the cast to be exact.
const fn sql_id(profile: ProfileId) -> i64 {
    profile.0.cast_signed()
}

/// Matches the columns named in [`search::COLUMNS`].
fn entry(row: &Row<'_>) -> SqlResult<HistoryEntry> {
    Ok(HistoryEntry {
        id: row.get(0)?,
        profile: ProfileId(row.get::<_, i64>(1)?.cast_unsigned()),
        url: row.get(2)?,
        title: row.get(3)?,
        favicon: row.get(4)?,
        visited_at: Timestamp(row.get(5)?),
        visit_count: row.get(6)?,
    })
}
