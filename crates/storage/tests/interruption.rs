//! What was saved survives the sudden end of the program, at any moment.
#![allow(clippy::unwrap_used, reason = "a helper that fails fails its test")]

use serde::{Deserialize, Serialize};
use solstice_application::ports::storage::{
    DocumentKey, Documents as _, History as _, HistoryQuery, Visit,
};
use solstice_domain::ids::ProfileId;
use solstice_domain::time::{HOUR, Timestamp};
use solstice_storage::{JsonDocuments, Migrations, SqliteHistory};
use std::env;
use std::io::{BufRead, BufReader, Write as _};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const KEY: DocumentKey = DocumentKey::Workspace;
const PROFILE: ProfileId = ProfileId(1);
/// Set for the program that gets killed, which is this one started again.
const VICTIM: &str = "SOLSTICE_TEST_VICTIM";
const DONE: &str = "saved ";

/// Long enough to be written in several pieces, and different each time.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Pages {
    number: u32,
    addresses: Vec<String>,
}

impl Pages {
    fn numbered(number: u32) -> Self {
        let addresses = (0..2_000 + number % 7 * 500)
            .map(|page| format!("https://example.com/{number}/{page}"))
            .collect();
        Self { number, addresses }
    }
}

fn victim() -> Option<PathBuf> {
    env::var_os(VICTIM).map(PathBuf::from)
}

fn say(number: u32) {
    let mut out = std::io::stdout().lock();
    writeln!(out, "\n{DONE}{number}").unwrap();
    out.flush().unwrap();
}

/// Runs a test of this file in another process, and kills it once it said `saved` that many
/// times. Returns the last number it said before.
fn kill_after(test: &str, directory: &Path, saves: usize) -> u32 {
    let mut child = Command::new(env::current_exe().unwrap())
        .args(["--exact", test, "--nocapture"])
        .env(VICTIM, directory)
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let lines = BufReader::new(child.stdout.take().unwrap()).lines();
    let last = lines
        .filter_map(|line| line.unwrap().strip_prefix(DONE)?.parse().ok())
        .nth(saves);
    child.kill().unwrap();
    child.wait().unwrap();
    last.unwrap()
}

fn open(directory: &Path) -> JsonDocuments {
    JsonDocuments::open(directory, Migrations::default()).unwrap()
}

fn history(directory: &Path) -> SqliteHistory {
    SqliteHistory::open(directory.join("history.db")).unwrap()
}

/// Goes on from what it finds, like a browser that starts again.
fn saves_documents_until_killed(directory: &Path) {
    let documents = open(directory);
    let found = documents.load::<Pages>(KEY).unwrap();
    let start = found.map_or(0, |found| found.value.number);
    for number in start + 1..=u32::MAX {
        documents.save(KEY, Pages::numbered(number));
        assert!(documents.flush().is_empty());
        say(number);
    }
}

fn records_visits_until_killed(directory: &Path) {
    let mut history = history(directory);
    let start = count(&history);
    for number in start + 1..=u32::MAX {
        history.record(&visit(number)).unwrap();
        say(number);
    }
}

fn visit(number: u32) -> Visit {
    Visit {
        profile: PROFILE,
        url: format!("https://example.com/{number}"),
        title: format!("Page {number}"),
        at: Timestamp(i64::from(number) * HOUR),
    }
}

fn count(history: &SqliteHistory) -> u32 {
    let everything = HistoryQuery {
        profile: PROFILE,
        text: String::new(),
        limit: 100_000,
        after: None,
    };
    let entries = history.search(&everything).unwrap().entries;
    entries.len().try_into().unwrap()
}

#[test]
fn a_document_is_whole_and_recent_after_a_sudden_end() {
    if let Some(directory) = victim() {
        return saves_documents_until_killed(&directory);
    }
    let directory = tempfile::tempdir().unwrap();
    for saves in 0..12 {
        let test = "a_document_is_whole_and_recent_after_a_sudden_end";
        let last = kill_after(test, directory.path(), saves);
        let found = open(directory.path()).load::<Pages>(KEY).unwrap().unwrap();
        assert!(!found.recovered);
        assert!(
            found.value.number >= last,
            "{} < {last}",
            found.value.number
        );
        assert_eq!(found.value, Pages::numbered(found.value.number));
    }
}

#[test]
fn no_visit_is_lost_by_a_sudden_end() {
    if let Some(directory) = victim() {
        return records_visits_until_killed(&directory);
    }
    let directory = tempfile::tempdir().unwrap();
    for saves in [0, 1, 5, 40, 200] {
        let last = kill_after("no_visit_is_lost_by_a_sudden_end", directory.path(), saves);
        assert!(count(&history(directory.path())) >= last);
    }
    let set_aside = directory.path().join("history.db.damaged");
    assert!(!set_aside.exists());
}
