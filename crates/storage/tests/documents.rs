//! Documents survive crashes, damage and format changes.
#![allow(clippy::unwrap_used, reason = "a helper that fails fails its test")]

use serde::{Deserialize, Serialize};
use serde_json::json;
use solstice_application::ports::storage::{DocumentKey, Documents, Loaded, StorageError};
use solstice_domain::ids::{BoardId, NoteId};
use solstice_storage::{JsonDocuments, Migrations};
use std::fs;
use std::path::{Path, PathBuf};
use tempfile::TempDir;

const KEY: DocumentKey = DocumentKey::Settings;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Preferences {
    size: u32,
}

fn open(directory: &TempDir) -> JsonDocuments {
    JsonDocuments::open(directory.path(), Migrations::default()).unwrap()
}

fn file(directory: &TempDir) -> PathBuf {
    directory.path().join("settings.json")
}

fn save_twice(directory: &TempDir) {
    let documents = open(directory);
    documents.save(KEY, Preferences { size: 1 });
    documents.flush();
    documents.save(KEY, Preferences { size: 2 });
}

fn load(directory: &TempDir) -> Result<Option<Loaded<Preferences>>, StorageError> {
    open(directory).load(KEY)
}

fn intact(size: u32) -> Loaded<Preferences> {
    Loaded {
        value: Preferences { size },
        recovered: false,
    }
}

fn recovered(size: u32) -> Loaded<Preferences> {
    Loaded {
        value: Preferences { size },
        recovered: true,
    }
}

fn names(directory: &Path) -> Vec<String> {
    let mut names: Vec<_> = fs::read_dir(directory)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

#[test]
fn a_document_that_was_never_saved_is_missing() {
    let directory = tempfile::tempdir().unwrap();
    assert_eq!(load(&directory).unwrap(), None);
}

#[test]
fn quitting_right_after_a_save_loses_nothing() {
    let directory = tempfile::tempdir().unwrap();
    save_twice(&directory);
    assert_eq!(load(&directory).unwrap(), Some(intact(2)));
}

#[test]
fn a_document_reads_as_it_was_last_saved() {
    let directory = tempfile::tempdir().unwrap();
    let documents = open(&directory);
    for size in 0..100 {
        documents.save(KEY, Preferences { size });
    }
    assert_eq!(documents.load(KEY).unwrap(), Some(intact(99)));
}

#[test]
fn a_damaged_document_is_replaced_by_the_previous_version() {
    let directory = tempfile::tempdir().unwrap();
    save_twice(&directory);
    fs::write(file(&directory), b"{\"version\":0,\"val").unwrap();
    assert_eq!(load(&directory).unwrap(), Some(recovered(1)));
}

#[test]
fn the_backup_survives_saves_made_after_a_recovery() {
    let directory = tempfile::tempdir().unwrap();
    save_twice(&directory);
    fs::write(file(&directory), b"garbage").unwrap();
    {
        let documents = open(&directory);
        assert_eq!(documents.load(KEY).unwrap(), Some(recovered(1)));
        documents.save(KEY, Preferences { size: 3 });
    }
    fs::write(file(&directory), b"garbage again").unwrap();
    assert_eq!(load(&directory).unwrap(), Some(recovered(1)));
}

#[test]
fn a_recovery_is_announced_once_and_lasts() {
    let directory = tempfile::tempdir().unwrap();
    save_twice(&directory);
    fs::write(file(&directory), b"garbage").unwrap();
    assert_eq!(load(&directory).unwrap(), Some(recovered(1)));
    // The user changed nothing since: nothing was saved again.
    assert_eq!(load(&directory).unwrap(), Some(intact(1)));
}

#[test]
fn a_note_brought_back_from_its_backup_is_still_listed_at_the_next_launch() {
    let directory = tempfile::tempdir().unwrap();
    let note = DocumentKey::Note(NoteId(1));
    {
        let documents = open(&directory);
        documents.save(note, "one");
        documents.flush();
        documents.save(note, "two");
    }
    fs::write(directory.path().join("note-1.json"), b"garbage").unwrap();
    for _ in 0..3 {
        let documents = open(&directory);
        assert_eq!(documents.keys().unwrap(), [note]);
        let found = documents.load::<String>(note).unwrap();
        assert_eq!(found.unwrap().value, "one");
    }
}

#[test]
fn a_document_that_only_has_a_backup_is_listed() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(
        directory.path().join("note-1.json.backup"),
        br#"{"version":0,"value":"one"}"#,
    )
    .unwrap();
    let documents = open(&directory);
    assert_eq!(documents.keys().unwrap(), [DocumentKey::Note(NoteId(1))]);
}

#[test]
fn what_was_set_aside_is_never_replaced_by_what_is_set_aside_later() {
    let directory = tempfile::tempdir().unwrap();
    for (content, reason) in [
        ("first damage", "damaged"),
        ("second damage", "damaged"),
        (r#"{"version":8,"value":"mine"}"#, "newer"),
        (r#"{"version":9,"value":"mine"}"#, "newer"),
    ] {
        fs::write(file(&directory), content).unwrap();
        assert!(load(&directory).is_err(), "{reason}");
    }
    let kept: Vec<String> = names(directory.path())
        .iter()
        .map(|name| fs::read_to_string(directory.path().join(name)).unwrap())
        .collect();
    assert_eq!(kept.len(), 4, "{kept:?}");
}

#[test]
fn a_document_set_aside_is_known_until_it_is_removed() {
    let directory = tempfile::tempdir().unwrap();
    let board = directory.path().join("board-4.json");
    fs::write(&board, b"garbage").unwrap();
    let documents = open(&directory);
    assert!(!documents.has_boards_aside().unwrap());
    assert!(
        documents
            .load::<String>(DocumentKey::Board(BoardId(4)))
            .is_err()
    );
    assert!(documents.has_boards_aside().unwrap());
    fs::remove_file(directory.path().join("board-4.json.damaged")).unwrap();
    assert!(!documents.has_boards_aside().unwrap());
}

#[test]
fn a_document_without_usable_version_is_an_error_and_is_kept_aside() {
    let directory = tempfile::tempdir().unwrap();
    fs::write(file(&directory), b"garbage").unwrap();
    assert_eq!(
        load(&directory),
        Err(StorageError::Damaged("settings".into()))
    );
    assert_eq!(names(directory.path()), ["settings.json.damaged"]);
}

#[test]
fn a_document_of_another_shape_counts_as_damaged() {
    let directory = tempfile::tempdir().unwrap();
    open(&directory).save(KEY, "not preferences");
    assert!(matches!(load(&directory), Err(StorageError::Damaged(_))));
}

#[test]
fn earlier_formats_are_upgraded_step_by_step() {
    let directory = tempfile::tempdir().unwrap();
    open(&directory).save(KEY, json!({ "width": 7 }));
    let migrations = Migrations::default()
        .then(KEY, |value| Ok(json!({ "length": value["width"] })))
        .then(DocumentKey::Workspace, |_| Err("unrelated".into()))
        .then(KEY, |value| Ok(json!({ "size": value["length"] })));
    let documents = JsonDocuments::open(directory.path(), migrations).unwrap();
    assert_eq!(documents.load(KEY).unwrap(), Some(intact(7)));
    // Saved in the new format: nothing is upgraded twice.
    documents.save(KEY, Preferences { size: 8 });
    assert_eq!(documents.load(KEY).unwrap(), Some(intact(8)));
}

#[test]
fn a_document_from_a_newer_version_is_refused_and_kept() {
    let directory = tempfile::tempdir().unwrap();
    let newer = br#"{"version":9,"value":{"size":1,"more":true}}"#;
    fs::write(file(&directory), newer).unwrap();
    let documents = open(&directory);
    assert_eq!(
        documents.load::<Preferences>(KEY),
        Err(StorageError::TooRecent("settings".into()))
    );
    documents.save(KEY, Preferences { size: 2 });
    documents.flush();
    let kept = directory.path().join("settings.json.newer");
    assert_eq!(fs::read(kept).unwrap(), newer);
}

#[test]
fn boards_and_notes_are_listed_until_deleted() {
    let directory = tempfile::tempdir().unwrap();
    let documents = open(&directory);
    let (board, note) = (DocumentKey::Board(BoardId(3)), DocumentKey::Note(NoteId(1)));
    documents.save(note, "note");
    documents.save(board, "one");
    documents.save(KEY, "settings");
    documents.flush();
    documents.save(board, "two");
    assert_eq!(documents.keys().unwrap(), [KEY, board, note]);

    documents.delete(board);
    assert_eq!(documents.keys().unwrap(), [KEY, note]);
    assert_eq!(documents.load::<String>(board).unwrap(), None);
}

#[test]
fn a_save_that_fails_is_reported_once() {
    let directory = tempfile::tempdir().unwrap();
    let documents = open(&directory);
    // A directory in the place of the file cannot be replaced.
    fs::create_dir(file(&directory)).unwrap();
    documents.save(KEY, Preferences { size: 1 });
    let failures = documents.flush();
    assert_eq!(failures.len(), 1);
    assert_eq!(failures[0].key, KEY);
    assert!(documents.flush().is_empty());
}

#[test]
fn a_directory_that_does_not_exist_yet_is_created() {
    let place = tempfile::tempdir().unwrap();
    let directory = place.path().join("profile/documents");
    let documents = JsonDocuments::open(&directory, Migrations::default()).unwrap();
    documents.save(KEY, Preferences { size: 1 });
    assert_eq!(documents.flush(), []);
    assert!(directory.join("settings.json").exists());
}

#[test]
fn a_save_that_failed_is_made_again_once_it_is_possible() {
    let directory = tempfile::tempdir().unwrap();
    let documents = open(&directory);
    let obstacle = file(&directory);
    fs::create_dir(&obstacle).unwrap();
    documents.save(KEY, Preferences { size: 1 });
    assert_eq!(documents.flush().len(), 1);
    documents.retry();
    assert!(documents.flush().is_empty(), "the user already knows");
    fs::remove_dir(&obstacle).unwrap();
    documents.retry();
    documents.flush();
    assert_eq!(load(&directory).unwrap(), Some(intact(1)));
}

#[test]
fn quitting_tries_once_more_what_failed() {
    let directory = tempfile::tempdir().unwrap();
    let documents = open(&directory);
    let obstacle = file(&directory);
    fs::create_dir(&obstacle).unwrap();
    documents.save(KEY, Preferences { size: 1 });
    documents.flush();
    fs::remove_dir(&obstacle).unwrap();
    assert!(documents.flush().is_empty());
    assert_eq!(load(&directory).unwrap(), Some(intact(1)));
}

#[test]
fn an_old_value_that_failed_never_replaces_a_newer_one() {
    let directory = tempfile::tempdir().unwrap();
    let documents = open(&directory);
    let obstacle = file(&directory);
    fs::create_dir(&obstacle).unwrap();
    documents.save(KEY, Preferences { size: 1 });
    documents.flush();
    fs::remove_dir(&obstacle).unwrap();
    documents.save(KEY, Preferences { size: 2 });
    documents.retry();
    documents.flush();
    assert_eq!(documents.load(KEY).unwrap(), Some(intact(2)));
}

#[test]
fn a_new_failure_after_a_success_is_reported_again() {
    let directory = tempfile::tempdir().unwrap();
    let documents = open(&directory);
    let obstacle = file(&directory);
    for size in 0..2 {
        fs::create_dir(&obstacle).unwrap();
        documents.save(KEY, Preferences { size });
        assert_eq!(documents.flush().len(), 1);
        fs::remove_dir(&obstacle).unwrap();
        documents.save(KEY, Preferences { size });
        assert!(documents.flush().is_empty());
        fs::remove_file(&obstacle).unwrap();
    }
}

#[test]
fn what_was_erased_from_a_document_can_be_erased_from_its_backup_too() {
    let directory = tempfile::tempdir().unwrap();
    let documents = open(&directory);
    documents.save(KEY, "a visit to secret.example");
    documents.flush();
    documents.save(KEY, "nothing");
    documents.forget_previous(KEY);
    documents.flush();
    for name in names(directory.path()) {
        let content = fs::read_to_string(directory.path().join(&name)).unwrap();
        assert!(!content.contains("secret"), "{name}");
    }
    // The document is still protected from damage.
    fs::write(file(&directory), b"garbage").unwrap();
    let again = documents.load::<String>(KEY).unwrap().unwrap();
    assert_eq!(again.value, "nothing");
}
