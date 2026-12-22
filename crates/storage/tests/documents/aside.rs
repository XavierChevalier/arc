//! What cannot be read is kept, next to what takes its place.

use super::{KEY, Preferences, file, load, names, open, recovered, save_twice};
use solstice_application::ports::storage::{DocumentKey, Documents, StorageError};
use solstice_domain::ids::BoardId;
use std::fs;

/// Neither can be read: spoiled, or written by a later version.
const SPOILED: &str = "garbage";
const NEWER: &str = r#"{"version":9,"value":"mine"}"#;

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
fn a_document_without_any_usable_copy_is_announced_once_and_every_copy_is_kept() {
    for (document, backup) in [
        (Some(SPOILED), SPOILED),
        (Some(NEWER), NEWER),
        (Some(SPOILED), NEWER),
        (Some(NEWER), SPOILED),
        (None, SPOILED),
        (None, NEWER),
    ] {
        let directory = tempfile::tempdir().unwrap();
        if let Some(content) = document {
            fs::write(file(&directory), content).unwrap();
        }
        fs::write(directory.path().join("settings.json.backup"), backup).unwrap();
        assert!(load(&directory).is_err(), "{document:?}, {backup}");
        // The user changed nothing since: nothing was saved again.
        assert_eq!(load(&directory).unwrap(), None, "{document:?}, {backup}");
        let kept = names(directory.path()).len();
        assert_eq!(kept, usize::from(document.is_some()) + 1);
    }
}

#[test]
fn the_previous_version_takes_over_from_a_document_that_is_too_recent() {
    let directory = tempfile::tempdir().unwrap();
    save_twice(&directory);
    fs::write(file(&directory), NEWER).unwrap();
    assert_eq!(load(&directory).unwrap(), Some(recovered(1)));
    let kept = directory.path().join("settings.json.newer");
    assert_eq!(fs::read_to_string(kept).unwrap(), NEWER);
}

#[test]
fn a_board_whose_only_copy_was_a_spoiled_backup_is_known_to_be_aside() {
    for spoiled in [SPOILED, NEWER] {
        let directory = tempfile::tempdir().unwrap();
        fs::write(directory.path().join("board-4.json.backup"), spoiled).unwrap();
        let documents = open(&directory);
        let board = DocumentKey::Board(BoardId(4));
        assert!(documents.load::<String>(board).is_err());
        assert!(documents.has_boards_aside().unwrap(), "{spoiled}");
        assert_eq!(documents.keys().unwrap(), [], "{spoiled}");
    }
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
