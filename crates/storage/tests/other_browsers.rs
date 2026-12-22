//! The databases of other browsers, as they leave them on disk.
#![allow(clippy::unwrap_used, reason = "a helper that fails fails its test")]

use rusqlite::Connection;
use solstice_application::ports::storage::StorageError;
use solstice_domain::importing::{ImportedData, ImportedNode, MAX_IMPORTED_VISITS};
use solstice_domain::time::Timestamp;
use solstice_storage::{forget_other_browsers, read_other_browser};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use tempfile::TempDir;

const CHROMIUM: &str = "
    CREATE TABLE urls (id INTEGER PRIMARY KEY AUTOINCREMENT, url LONGVARCHAR, title LONGVARCHAR,
        visit_count INTEGER DEFAULT 0 NOT NULL, typed_count INTEGER DEFAULT 0 NOT NULL,
        last_visit_time INTEGER NOT NULL, hidden INTEGER DEFAULT 0 NOT NULL);
    INSERT INTO urls (url, title, visit_count, last_visit_time, hidden) VALUES
        ('https://old.example/', 'Old', 2, 13404473600000000, 0),
        ('https://new.example/', 'New', 7, 13404473601000000, 0),
        ('https://frame.example/', 'Frame', 1, 13404473602000000, 1),
        ('chrome://settings/', 'Settings', 1, 13404473603000000, 0),
        ('https://typed.example/', 'Never opened', 0, 0, 0);";

const FIREFOX: &str = "
    CREATE TABLE moz_places (id INTEGER PRIMARY KEY, url LONGVARCHAR, title LONGVARCHAR,
        visit_count INTEGER DEFAULT 0, hidden INTEGER DEFAULT 0 NOT NULL,
        last_visit_date INTEGER, guid TEXT);
    CREATE TABLE moz_bookmarks (id INTEGER PRIMARY KEY, type INTEGER, fk INTEGER DEFAULT NULL,
        parent INTEGER, position INTEGER, title LONGVARCHAR, guid TEXT);
    INSERT INTO moz_places (id, url, title, visit_count, hidden, last_visit_date) VALUES
        (1, 'https://news.example/', 'News', 3, 0, 1760000000000000),
        (2, 'https://untitled.example/', NULL, 1, 0, 1760000001000000),
        (3, 'https://rye.example/', 'Rye', 0, 0, NULL),
        (4, 'place:sort=8&maxResults=10', NULL, 0, 0, NULL);
    INSERT INTO moz_bookmarks (id, type, fk, parent, position, title, guid) VALUES
        (1, 2, NULL, 0, 0, '', 'root________'),
        (2, 2, NULL, 1, 0, 'menu', 'menu________'),
        (3, 2, NULL, 1, 1, 'toolbar', 'toolbar_____'),
        (4, 2, NULL, 1, 2, 'tags', 'tags________'),
        (5, 2, NULL, 4, 0, 'bread', 'aaaaaaaaaaaa'),
        (6, 1, 3, 5, 0, NULL, 'bbbbbbbbbbbb'),
        (7, 2, NULL, 2, 1, 'Bread', 'cccccccccccc'),
        (8, 1, 3, 7, 0, 'Rye', 'dddddddddddd'),
        (9, 3, NULL, 2, 0, '', 'eeeeeeeeeeee'),
        (10, 1, 1, 3, 1, 'News', 'ffffffffffff'),
        (11, 1, 4, 3, 0, 'Most visited', 'gggggggggggg');";

struct Place {
    directory: TempDir,
}

impl Place {
    fn new() -> Self {
        Self {
            directory: tempfile::tempdir().unwrap(),
        }
    }

    fn original(&self) -> PathBuf {
        self.directory.path().join("profile/History")
    }

    fn workshop(&self) -> PathBuf {
        self.directory.path().join("importing")
    }

    /// The other browser at work; its last writes stay in the journal while it runs.
    fn running(&self, content: &str) -> Connection {
        fs::create_dir_all(self.original().parent().unwrap()).unwrap();
        let browser = Connection::open(self.original()).unwrap();
        browser.pragma_update(None, "journal_mode", "wal").unwrap();
        browser.execute_batch(content).unwrap();
        browser
    }

    fn read(&self) -> Result<ImportedData, StorageError> {
        read_other_browser(&self.original(), &self.workshop())
    }
}

fn visited(data: &ImportedData) -> Vec<(&str, &str, i64, u32)> {
    let visits = data.history.iter();
    visits
        .map(|it| (&*it.url, &*it.title, it.visited_at.0, it.visit_count))
        .collect()
}

fn files(directory: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let entries = fs::read_dir(directory).unwrap();
    entries
        .map(|entry| entry.unwrap().path())
        .map(|path| (path.clone(), fs::read(&path).unwrap()))
        .collect()
}

#[test]
fn the_history_of_a_chromium_browser_comes_with_its_last_visits_first() {
    let place = Place::new();
    drop(place.running(CHROMIUM));
    let data = place.read().unwrap();
    let expected = [
        ("https://new.example/", "New", 1_760_000_001_000, 7),
        ("https://old.example/", "Old", 1_760_000_000_000, 2),
    ];
    assert_eq!(visited(&data), expected);
    assert!(data.bookmarks.is_empty());
}

#[test]
fn a_firefox_browser_gives_its_history_and_its_bookmarks() {
    let place = Place::new();
    drop(place.running(FIREFOX));
    let data = place.read().unwrap();
    let expected = [
        ("https://untitled.example/", "", 1_760_000_001_000, 1),
        ("https://news.example/", "News", 1_760_000_000_000, 3),
    ];
    assert_eq!(visited(&data), expected);
    let link = |title: &str, url: &str| ImportedNode::Link {
        title: title.into(),
        url: url.into(),
    };
    let bread = ImportedNode::Folder {
        name: "Bread".into(),
        children: vec![link("Rye", "https://rye.example/")],
    };
    assert_eq!(
        data.bookmarks,
        [link("News", "https://news.example/"), bread]
    );
}

#[test]
fn a_browser_that_is_running_is_read_up_to_its_last_visit_and_not_disturbed() {
    let place = Place::new();
    let browser = place.running(CHROMIUM);
    let everything = "PRAGMA wal_checkpoint(TRUNCATE)";
    browser.query_row(everything, [], |_| Ok(())).unwrap();
    browser
        .execute_batch(
            "BEGIN; INSERT INTO urls (url, title, visit_count, last_visit_time)
             VALUES ('https://now.example/', 'Now', 1, 13404473609000000); COMMIT;",
        )
        .unwrap();
    let profile = place.original().parent().unwrap().to_owned();
    let before = files(&profile);
    let data = place.read().unwrap();
    assert_eq!(data.history[0].url, "https://now.example/");
    assert_eq!(files(&profile), before);
}

#[test]
fn no_copy_is_left_behind_even_by_an_import_that_was_interrupted() {
    let place = Place::new();
    drop(place.running(CHROMIUM));
    place.read().unwrap();
    assert!(!place.workshop().exists());

    fs::create_dir(place.workshop()).unwrap();
    fs::write(place.workshop().join("copy.db"), b"half a copy").unwrap();
    forget_other_browsers(&place.workshop()).unwrap();
    assert!(!place.workshop().exists());
    forget_other_browsers(&place.workshop()).unwrap();
}

#[test]
fn a_file_that_is_not_such_a_database_is_refused_and_leaves_nothing() {
    for content in [
        &b"not a database, but long enough to look like one"[..],
        b"",
    ] {
        let place = Place::new();
        fs::create_dir_all(place.original().parent().unwrap()).unwrap();
        fs::write(place.original(), content).unwrap();
        assert!(place.read().is_err());
        assert!(!place.workshop().exists());
    }
    assert!(Place::new().read().is_err());
}

#[test]
fn a_very_long_history_loses_its_oldest_pages_only() {
    let place = Place::new();
    let browser = place.running(CHROMIUM);
    browser
        .execute_batch(&format!(
            "WITH RECURSIVE count (n) AS (SELECT 1 UNION ALL SELECT n + 1 FROM count WHERE n < {})
             INSERT INTO urls (url, title, visit_count, last_visit_time)
             SELECT 'https://many.example/' || n, 'x', 1, 13404473610000000 + n * 1000000 FROM count",
            MAX_IMPORTED_VISITS + 5
        ))
        .unwrap();
    drop(browser);
    let data = place.read().unwrap();
    assert_eq!(data.history.len(), MAX_IMPORTED_VISITS);
    let newest = 1_760_000_010_000 + i64::try_from(MAX_IMPORTED_VISITS + 5).unwrap() * 1_000;
    assert_eq!(data.history[0].visited_at, Timestamp(newest));
}

/// `SQLite` accepts anything in any column.
#[test]
fn a_row_that_makes_no_sense_does_not_hide_the_others() {
    let place = Place::new();
    let browser = place.running(CHROMIUM);
    browser
        .execute_batch(
            "INSERT INTO urls (url, title, visit_count, last_visit_time) VALUES
                (x'ff00', 'x', 1, 13404473605000000),
                ('https://blob.example/', x'ff00', -4, 13404473606000000),
                ('https://text.example/', 'x', 'many', 13404473607000000),
                ('https://later.example/', 'x', 1, 'tomorrow');",
        )
        .unwrap();
    drop(browser);
    let data = place.read().unwrap();
    let urls: Vec<_> = data.history.iter().map(|visit| &*visit.url).collect();
    let expected = [
        "https://blob.example/",
        "https://new.example/",
        "https://old.example/",
    ];
    assert_eq!(urls, expected);
}
