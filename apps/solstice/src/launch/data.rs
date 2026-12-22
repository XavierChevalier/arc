//! Everything saved by previous runs, brought back.

use solstice_application::Documents as Saved;
use solstice_application::ports::storage::{DocumentKey, Documents, StorageError};
use solstice_domain::ids::DownloadId;
use solstice_storage::{Directories, JsonDocuments, Migrations};

/// The documents, and what they held at the start.
#[derive(Debug)]
pub struct Data {
    pub documents: JsonDocuments,
    pub saved: Saved,
    /// Something was damaged, or comes from a later version. It is kept aside, and what is used
    /// instead may be older, or empty.
    pub recovered: bool,
    /// Something of it had no usable version at all: it is empty.
    pub started_over: bool,
}

impl Data {
    /// # Errors
    /// When documents exist but cannot be read for now: starting without them would replace them.
    pub fn load(directories: &Directories) -> Result<Self, StorageError> {
        directories.create()?;
        let documents = JsonDocuments::open(directories.documents(), Migrations::default())?;
        let mut reader = Reader {
            documents: &documents,
            recovered: false,
            started_over: false,
        };
        let mut saved = Saved {
            workspace: reader.read(DocumentKey::Workspace)?,
            settings: reader.read_or_default(DocumentKey::Settings)?,
            tweaks: reader.read_or_default(DocumentKey::Tweaks)?,
            rules: reader.read_or_default(DocumentKey::RoutingRules)?,
            grants: reader.read_or_default(DocumentKey::Permissions)?,
            never_save: reader.read_or_default(DocumentKey::NeverSavePasswords)?,
            zooms: reader.read_or_default(DocumentKey::Zooms)?,
            downloads: reader.read_or_default(DocumentKey::Downloads)?,
            session: reader.read_or_default(DocumentKey::Session)?,
            ..Saved::default()
        };
        for key in documents.keys()? {
            if let DocumentKey::Board(_) = key {
                saved.boards.extend(reader.read(key)?);
            }
        }
        let Reader {
            recovered,
            started_over,
            ..
        } = reader;
        Ok(Self {
            documents,
            saved,
            recovered,
            started_over,
        })
    }

    /// Downloads are numbered by the engine, which must not reuse the number of an old one.
    pub fn first_download(&self) -> DownloadId {
        let numbers = self.saved.downloads.iter().map(|download| download.id.0);
        DownloadId(numbers.max().map_or(1, |last| last.saturating_add(1)))
    }
}

struct Reader<'a> {
    documents: &'a JsonDocuments,
    recovered: bool,
    started_over: bool,
}

impl Reader<'_> {
    fn read<T: serde::de::DeserializeOwned>(
        &mut self,
        key: DocumentKey,
    ) -> Result<Option<T>, StorageError> {
        match self.documents.load::<T>(key) {
            Ok(None) => Ok(None),
            Ok(Some(loaded)) => {
                self.recovered |= loaded.recovered;
                Ok(Some(loaded.value))
            }
            Err(error @ (StorageError::Damaged(_) | StorageError::TooRecent(_))) => {
                tracing::error!(%error, "a document is left aside");
                self.recovered = true;
                self.started_over = true;
                Ok(None)
            }
            Err(error) => Err(error),
        }
    }

    fn read_or_default<T: serde::de::DeserializeOwned + Default>(
        &mut self,
        key: DocumentKey,
    ) -> Result<T, StorageError> {
        Ok(self.read(key)?.unwrap_or_default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use solstice_domain::canvas::Board;
    use solstice_domain::ids::BoardId;
    use solstice_domain::settings::Settings;
    use solstice_domain::theme::Rgb;
    use solstice_domain::time::Timestamp;
    use std::fs;
    use std::path::Path;
    use tempfile::TempDir;

    fn load(root: &TempDir) -> Data {
        Data::load(&Directories::rooted_at(root.path())).unwrap()
    }

    fn board(number: u64) -> Board {
        Board {
            id: BoardId(number),
            name: "Kitchen".into(),
            background: Rgb::new(255, 255, 255),
            shapes: Vec::new(),
            updated_at: Timestamp(0),
        }
    }

    /// Replaces every file of the documents whose name contains `name`.
    fn spoil(directory: &Path, name: &str) {
        for entry in fs::read_dir(directory).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                spoil(&path, name);
            } else if path.to_string_lossy().contains(name) {
                fs::write(path, b"{{").unwrap();
            }
        }
    }

    #[test]
    fn a_first_launch_finds_nothing_and_creates_the_directories() {
        let root = tempfile::tempdir().unwrap();
        let data = load(&root);
        assert!(data.saved.workspace.is_none());
        assert!(!data.recovered);
        assert_eq!(data.first_download(), DownloadId(1));
        assert!(Directories::rooted_at(root.path()).assets().is_dir());
    }

    #[test]
    fn what_was_saved_comes_back_with_every_board() {
        let root = tempfile::tempdir().unwrap();
        let settings = Settings {
            show_toolbar: true,
            ..Settings::default()
        };
        {
            let data = load(&root);
            data.documents.save(DocumentKey::Settings, settings.clone());
            for number in [3, 4] {
                let board = board(number);
                data.documents.save(DocumentKey::Board(board.id), board);
            }
        }
        let data = load(&root);
        assert_eq!(data.saved.settings, settings);
        assert_eq!(data.saved.boards.len(), 2);
        assert!(!data.recovered);
    }

    #[test]
    fn a_damaged_document_does_not_prevent_the_others_from_loading() {
        let root = tempfile::tempdir().unwrap();
        {
            let data = load(&root);
            let board = board(3);
            data.documents.save(DocumentKey::Board(board.id), board);
            data.documents
                .save(DocumentKey::Settings, Settings::default());
        }
        spoil(root.path(), "settings");
        let data = load(&root);
        assert!(data.recovered);
        assert_eq!(data.saved.settings, Settings::default());
        assert_eq!(data.saved.boards.len(), 1);
    }

    #[test]
    fn what_has_no_good_copy_is_announced_once() {
        let root = tempfile::tempdir().unwrap();
        for _ in 0..2 {
            // The second save leaves a copy of the first.
            let settings = Settings::default();
            load(&root).documents.save(DocumentKey::Settings, settings);
        }
        spoil(root.path(), "settings");
        let data = load(&root);
        assert!(data.recovered && data.started_over);
        let data = load(&root);
        assert!(!data.recovered && !data.started_over);
    }
}
