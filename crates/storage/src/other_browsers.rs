//! The history of other browsers, and the bookmarks that come with it.
//!
//! Their databases may be in use at this moment. They are never opened: a copy is, for reading
//! only, and it is gone when the reading ends.

use crate::database::{failure, with_journal};
use crate::private_files::{create_directory, describe};
use rusqlite::{Connection, OpenFlags, Row};
use solstice_application::ports::storage::StorageError;
use solstice_domain::importing::{
    BookmarkRow, Epoch, ImportedData, ImportedVisit, MAX_IMPORTED_VISITS, imported_bookmarks,
    imported_visit,
};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Ten years of browsing take less.
const LARGEST_DATABASE: u64 = 1024 * 1024 * 1024;
/// Bookmarks are read as a tree afterwards: this bounds the memory that a damaged file can take.
const MOST_BOOKMARKS: usize = 100_000;

/// Reads the database at `original`. The copy goes in `workshop`, a directory of its own that is
/// emptied before and after.
pub fn read_other_browser(original: &Path, workshop: &Path) -> Result<ImportedData, StorageError> {
    let copy = Copy::of(original, workshop).map_err(|error| describe(original, &error))?;
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    Connection::open_with_flags(&copy.database, flags)
        .and_then(|connection| read(&connection))
        .map_err(|error| failure(original, &error))
}

/// Removes what an interrupted import left: the history of another browser does not lie around.
pub fn forget_other_browsers(workshop: &Path) -> io::Result<()> {
    match fs::remove_dir_all(workshop) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

#[derive(Debug)]
struct Copy {
    workshop: PathBuf,
    database: PathBuf,
}

impl Copy {
    fn of(original: &Path, workshop: &Path) -> io::Result<Self> {
        if fs::metadata(original)?.len() > LARGEST_DATABASE {
            return Err(io::ErrorKind::FileTooLarge.into());
        }
        forget_other_browsers(workshop)?;
        create_directory(workshop).map_err(io::Error::other)?;
        // From here on, leaving in any way removes the copy.
        let copy = Self {
            workshop: workshop.into(),
            database: workshop.join("copy.db"),
        };
        fs::copy(original, &copy.database)?;
        // The last visits of a browser that is running are still in its write-ahead log.
        match fs::copy(
            with_journal(original, "-wal"),
            with_journal(&copy.database, "-wal"),
        ) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
            _ => Ok(copy),
        }
    }
}

impl Drop for Copy {
    fn drop(&mut self) {
        if let Err(error) = forget_other_browsers(&self.workshop) {
            tracing::warn!(%error, "the copy of an imported history was not removed");
        }
    }
}

fn read(sql: &Connection) -> rusqlite::Result<ImportedData> {
    // The file comes from elsewhere: nothing in it may run.
    sql.pragma_update(None, "trusted_schema", false)?;
    if sql.table_exists(None, "moz_places")? {
        Ok(ImportedData {
            history: visits(sql, FIREFOX_VISITS, Epoch::Year1970)?,
            bookmarks: imported_bookmarks(bookmarks(sql)?, &roots(sql)?),
            ..ImportedData::default()
        })
    } else {
        Ok(ImportedData {
            history: visits(sql, CHROMIUM_VISITS, Epoch::Year1601)?,
            ..ImportedData::default()
        })
    }
}

/// Hidden pages are those nobody chose to see: frames, and stops on the way to another page.
const CHROMIUM_VISITS: &str = "SELECT url, title, last_visit_time, visit_count FROM urls
    WHERE hidden = 0 AND last_visit_time > 0 ORDER BY last_visit_time DESC";
const FIREFOX_VISITS: &str = "SELECT url, title, last_visit_date, visit_count FROM moz_places
    WHERE hidden = 0 AND last_visit_date > 0 AND visit_count > 0 ORDER BY last_visit_date DESC";

fn visits(sql: &Connection, query: &str, epoch: Epoch) -> rusqlite::Result<Vec<ImportedVisit>> {
    let mut statement = sql.prepare(query)?;
    let mut rows = statement.query([])?;
    let mut visits = Vec::new();
    while visits.len() < MAX_IMPORTED_VISITS
        && let Some(row) = rows.next()?
    {
        visits.extend(visit(row, epoch));
    }
    Ok(visits)
}

/// Any column can hold anything: a row that makes no sense is skipped, not the whole file.
fn visit(row: &Row<'_>, epoch: Epoch) -> Option<ImportedVisit> {
    let url: String = row.get(0).ok()?;
    let title: Option<String> = row.get(1).unwrap_or_default();
    let title = title.unwrap_or_default();
    imported_visit(&url, &title, row.get(2).ok()?, epoch, row.get(3).ok()?)
}

/// The bar comes first: it is what the user sees all day. The folder of labels is left out, since
/// everything in it is also elsewhere.
fn roots(sql: &Connection) -> rusqlite::Result<Vec<i64>> {
    const ROOTS: [&str; 4] = [
        "toolbar_____",
        "menu________",
        "unfiled_____",
        "mobile______",
    ];
    let mut statement = sql.prepare("SELECT id FROM moz_bookmarks WHERE guid = ?1")?;
    let mut roots = Vec::new();
    for guid in ROOTS {
        let found = statement.query_map([guid], |row| row.get::<_, i64>(0))?;
        roots.extend(found.collect::<rusqlite::Result<Vec<_>>>()?);
    }
    Ok(roots)
}

fn bookmarks(sql: &Connection) -> rusqlite::Result<Vec<BookmarkRow>> {
    let mut statement = sql.prepare(
        "SELECT bookmark.id, bookmark.parent, bookmark.title, place.url
         FROM moz_bookmarks AS bookmark LEFT JOIN moz_places AS place ON place.id = bookmark.fk
         ORDER BY bookmark.parent, bookmark.position LIMIT ?1",
    )?;
    let row = |row: &Row<'_>| {
        Ok(BookmarkRow {
            id: row.get(0)?,
            parent: row.get(1)?,
            title: row.get::<_, Option<String>>(2)?.unwrap_or_default(),
            url: row.get(3)?,
        })
    };
    let rows = statement.query_map([MOST_BOOKMARKS as i64], row)?;
    Ok(rows.filter_map(Result::ok).collect())
}
