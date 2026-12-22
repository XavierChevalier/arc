//! One JSON file per document, with the previous version next to it.

use super::migrations::{Migrations, kind};
use crate::private_files::{
    create_directory, describe, duplicate, keep_copy, read, remove_if_present, set_aside,
    with_suffix, write_atomically,
};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use solstice_application::ports::storage::{DocumentKey, Loaded, StorageError};
use solstice_domain::ids::BoardId;
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

const EXTENSION: &str = "json";
const BACKUP: &str = "backup";
/// Files set aside, by reason.
const DAMAGED: &str = "damaged";
const NEWER: &str = "newer";

#[derive(Serialize)]
struct Envelope<'a, T> {
    version: usize,
    value: &'a T,
}

#[derive(Deserialize)]
struct AnyEnvelope {
    version: usize,
    value: Value,
}

enum Unreadable {
    Missing,
    Damaged(String),
    TooRecent,
    Storage(StorageError),
}

#[derive(Clone, Debug)]
pub(super) struct DocumentFiles {
    directory: PathBuf,
    migrations: Migrations,
}

impl DocumentFiles {
    pub(super) fn open(directory: PathBuf, migrations: Migrations) -> Result<Self, StorageError> {
        create_directory(&directory)?;
        Ok(Self {
            directory,
            migrations,
        })
    }

    pub(super) fn encode<T: Serialize>(&self, key: DocumentKey, value: &T) -> Encoded {
        let envelope = Envelope {
            version: self.migrations.current_version(key),
            value,
        };
        serde_json::to_vec(&envelope)
            .map_err(|error| StorageError::Failed(format!("{}: {error}", kind(key))))
    }

    pub(super) fn write(&self, key: DocumentKey, bytes: &[u8]) -> Result<(), StorageError> {
        let path = self.path(key);
        keep_copy(&path, &with_suffix(&path, BACKUP))?;
        write_atomically(&path, bytes)
    }

    /// The backup becomes what the document is now, without what was erased from it.
    pub(super) fn forget_previous(&self, key: DocumentKey) -> Result<(), StorageError> {
        let path = self.path(key);
        duplicate(&path, &with_suffix(&path, BACKUP))
    }

    pub(super) fn delete(&self, key: DocumentKey) -> Result<(), StorageError> {
        let path = self.path(key);
        remove_if_present(&with_suffix(&path, BACKUP))?;
        remove_if_present(&path)
    }

    pub(super) fn read<T: DeserializeOwned>(
        &self,
        key: DocumentKey,
    ) -> Result<Option<Loaded<T>>, StorageError> {
        let path = self.path(key);
        let backup = with_suffix(&path, BACKUP);
        let problem = match self.decode(key, &path) {
            Ok(value) => {
                return Ok(Some(Loaded {
                    value,
                    recovered: false,
                }));
            }
            Err(problem) => problem,
        };
        // Out of the way of the next save, which would otherwise make it the new backup.
        leave_aside(key, &path, &problem)?;
        let backup_problem = match self.decode(key, &backup) {
            Ok(value) => {
                // Back in its place at once: it may never be saved again.
                if let Err(error) = duplicate(&backup, &path) {
                    tracing::warn!(document = kind(key), %error, "a backup stays the only copy");
                }
                return Ok(Some(Loaded {
                    value,
                    recovered: true,
                }));
            }
            Err(problem) => problem,
        };
        // Out of the way of the next launch, which would otherwise find the same trouble again.
        leave_aside(key, &backup, &backup_problem)?;
        let name = kind(key).to_owned();
        match (problem, backup_problem) {
            (Unreadable::Missing, Unreadable::Missing) => Ok(None),
            (Unreadable::TooRecent, _) | (Unreadable::Missing, Unreadable::TooRecent) => {
                Err(StorageError::TooRecent(name))
            }
            _ => Err(StorageError::Damaged(name)),
        }
    }

    fn decode<T: DeserializeOwned>(&self, key: DocumentKey, path: &Path) -> Result<T, Unreadable> {
        let bytes = read(path)
            .map_err(Unreadable::Storage)?
            .ok_or(Unreadable::Missing)?;
        let damaged = |error: serde_json::Error| Unreadable::Damaged(error.to_string());
        let envelope: AnyEnvelope = serde_json::from_slice(&bytes).map_err(damaged)?;
        if envelope.version > self.migrations.current_version(key) {
            return Err(Unreadable::TooRecent);
        }
        let value = self
            .migrations
            .upgrade(key, envelope.version, envelope.value)
            .map_err(Unreadable::Damaged)?;
        serde_json::from_value(value).map_err(damaged)
    }

    /// A document that only has a backup is one too.
    pub(super) fn keys(&self) -> Result<Vec<DocumentKey>, StorageError> {
        let backup = format!(".{BACKUP}");
        let names = self.names()?;
        let names = names
            .iter()
            .map(|name| name.strip_suffix(&backup).unwrap_or(name));
        let keys: BTreeSet<DocumentKey> = names.filter_map(parse_file_name).collect();
        Ok(keys.into_iter().collect())
    }

    /// Whether boards that could not be read are kept next to the others.
    pub(super) fn has_boards_aside(&self) -> Result<bool, StorageError> {
        let of_backup = format!("{BACKUP}.");
        let is_board_aside = |name: &String| {
            name.split_once(".json.").is_some_and(|(board, reason)| {
                let reason = reason.strip_prefix(&of_backup).unwrap_or(reason);
                board.starts_with("board-")
                    && (reason.starts_with(DAMAGED) || reason.starts_with(NEWER))
            })
        };
        Ok(self.names()?.iter().any(is_board_aside))
    }

    fn names(&self) -> Result<Vec<String>, StorageError> {
        let failed = |error| describe(&self.directory, &error);
        let entries = fs::read_dir(&self.directory).map_err(failed)?;
        entries
            .map(|entry| Ok(entry.map_err(failed)?.file_name()))
            // The names of our files are plain letters.
            .filter_map(|name| name.map(|name| name.into_string().ok()).transpose())
            .collect()
    }

    fn path(&self, key: DocumentKey) -> PathBuf {
        self.directory.join(file_name(key))
    }
}

/// Keeps a copy that cannot be used under another name. An error means that nobody knows what the
/// copy is worth, and that it was left where it is.
fn leave_aside(key: DocumentKey, copy: &Path, problem: &Unreadable) -> Result<(), StorageError> {
    match problem {
        Unreadable::Missing => {}
        Unreadable::Damaged(reason) => {
            tracing::warn!(document = kind(key), reason, "a document is damaged");
            set_aside(copy, DAMAGED);
        }
        Unreadable::TooRecent => set_aside(copy, NEWER),
        Unreadable::Storage(error) => return Err(error.clone()),
    }
    Ok(())
}

pub(super) type Encoded = Result<Vec<u8>, StorageError>;

fn file_name(key: DocumentKey) -> String {
    let kind = kind(key);
    match key {
        DocumentKey::Board(BoardId(id)) => {
            format!("{kind}-{id}.{EXTENSION}")
        }
        _ => format!("{kind}.{EXTENSION}"),
    }
}

/// The inverse of [`file_name`]; `None` for backups and anything else in the directory.
fn parse_file_name(name: &str) -> Option<DocumentKey> {
    const SINGLETONS: [DocumentKey; 9] = [
        DocumentKey::Workspace,
        DocumentKey::Settings,
        DocumentKey::Tweaks,
        DocumentKey::RoutingRules,
        DocumentKey::Permissions,
        DocumentKey::NeverSavePasswords,
        DocumentKey::Zooms,
        DocumentKey::Downloads,
        DocumentKey::Session,
    ];
    let numbered = || {
        let (kind, id) = name.strip_suffix(".json")?.rsplit_once('-')?;
        let id = id.parse().ok()?;
        match kind {
            "board" => Some(DocumentKey::Board(BoardId(id))),
            _ => None,
        }
    };
    SINGLETONS
        .into_iter()
        .find(|key| file_name(*key) == name)
        .or_else(numbered)
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn any_key() -> impl Strategy<Value = DocumentKey> {
        prop_oneof![
            Just(DocumentKey::Workspace),
            Just(DocumentKey::Settings),
            Just(DocumentKey::Tweaks),
            Just(DocumentKey::RoutingRules),
            Just(DocumentKey::Permissions),
            Just(DocumentKey::NeverSavePasswords),
            Just(DocumentKey::Zooms),
            Just(DocumentKey::Downloads),
            Just(DocumentKey::Session),
            any::<u64>().prop_map(|id| DocumentKey::Board(BoardId(id))),
        ]
    }

    proptest! {
        #[test]
        fn every_document_is_found_back_from_its_file_name(key in any_key()) {
            prop_assert_eq!(parse_file_name(&file_name(key)), Some(key));
        }
    }

    #[test]
    fn backups_and_foreign_files_are_not_documents() {
        for name in [
            "workspace.json.backup",
            "board-x.json",
            "board-1.json.tmp",
            "teapot-1.json",
            ".DS_Store",
        ] {
            assert_eq!(parse_file_name(name), None, "{name}");
        }
    }
}
