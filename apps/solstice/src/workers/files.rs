//! Files the user reads, writes or adds to boards, on their own thread.

use super::Answers;
use crate::pictures::measure;
use solstice_application::effect::FileRequest;
use solstice_application::event::StorageEvent;
use solstice_application::ports::storage::Assets;
use solstice_domain::geometry::Size;
use solstice_domain::library::{sanitize_file_name, unique_file_name};
use solstice_platform::{UserFolders, installed_browsers};
use solstice_storage::{
    Background, FileAssets, forget_other_browsers, names_in, read_other_browser,
};
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

/// Another program may take the name we just found free, but not forever.
const ATTEMPTS: usize = 16;

#[derive(Debug)]
struct Cabinet {
    assets: FileAssets,
    folders: UserFolders,
    /// Where the database of another browser is copied while it is read.
    workshop: PathBuf,
}

#[derive(Debug)]
pub(crate) struct Files {
    thread: Background<Cabinet>,
    answers: Answers,
}

impl Files {
    pub(crate) fn new(
        assets: FileAssets,
        folders: UserFolders,
        workshop: PathBuf,
        answers: Answers,
    ) -> io::Result<Self> {
        let cabinet = Cabinet {
            assets,
            folders,
            workshop,
        };
        let thread = Background::spawn("files", cabinet)?;
        // An import that was cut short left a copy there.
        thread.submit(|cabinet| {
            if let Err(error) = forget_other_browsers(&cabinet.workshop) {
                tracing::warn!(%error, "the copy of another browser was not removed");
            }
        });
        Ok(Self { thread, answers })
    }

    /// `downloads` is the folder the user chose for downloads.
    pub(crate) fn request(&self, request: FileRequest, downloads: PathBuf) {
        let answers = self.answers.clone();
        self.thread.submit(move |cabinet| {
            if let Some(event) = cabinet.perform(request, &downloads) {
                answers.store(event);
            }
        });
    }
}

impl Cabinet {
    fn perform(&self, request: FileRequest, downloads: &Path) -> Option<StorageEvent> {
        let (ask, result) = match request {
            FileRequest::Read { ask, path, limit } => {
                let bytes = read(&path, limit);
                (
                    ask,
                    bytes.map(|bytes| StorageEvent::FileRead { ask, bytes }),
                )
            }
            FileRequest::Write { ask, path, bytes } => {
                let written = write_new(&path, &bytes);
                (
                    ask,
                    written.map(|path| StorageEvent::FileWritten { ask, path }),
                )
            }
            FileRequest::WritePicture {
                ask,
                file_name,
                png,
            } => {
                let written = self.write_picture(&file_name, &png, downloads);
                (
                    ask,
                    written.map(|path| StorageEvent::FileWritten { ask, path }),
                )
            }
            FileRequest::StoreAsset { ask, bytes } => {
                let stored = self.store(&bytes);
                let event = |(name, size)| StorageEvent::AssetStored { ask, name, size };
                (ask, stored.map(event))
            }
            FileRequest::ListDirectory { ask, path } => {
                let names = names_in(&path);
                return Some(StorageEvent::DirectoryListed { ask, names });
            }
            FileRequest::Delete(path) => {
                if let Err(error) = fs::remove_file(path) {
                    tracing::warn!(%error, "a file was not deleted");
                }
                return None;
            }
            FileRequest::KeepAssets(names) => {
                if let Err(error) = self.assets.keep_only(&names) {
                    tracing::warn!(%error, "old images were not removed");
                }
                return None;
            }
            FileRequest::ReadBrowser { ask, path } => {
                let data = read_other_browser(&path, &self.workshop).map_err(io::Error::other);
                (
                    ask,
                    data.map(|data| StorageEvent::BrowserRead { ask, data }),
                )
            }
            FileRequest::LookForBrowsers => {
                let found = installed_browsers(&self.folders.home);
                return Some(StorageEvent::BrowsersFound(found));
            }
        };
        Some(result.unwrap_or_else(|error| StorageEvent::FileRefused {
            ask,
            reason: error.to_string(),
        }))
    }

    /// In the folder of pictures, or with the downloads if there is none.
    fn write_picture(&self, name: &str, png: &[u8], downloads: &Path) -> io::Result<PathBuf> {
        let name = sanitize_file_name(name);
        let pictures = &self.folders.pictures;
        let folder = if pictures.is_dir() {
            pictures
        } else {
            downloads
        };
        write_new(&folder.join(name), png)
    }

    fn store(&self, bytes: &[u8]) -> io::Result<(String, Size)> {
        let (width, height) = measure(bytes).map_err(io::Error::other)?;
        let name = self.assets.store(bytes).map_err(io::Error::other)?;
        Ok((name, Size::new(width as f32, height as f32)))
    }
}

fn read(path: &Path, limit: usize) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    // One byte more tells a file that is just as long from one that is too long.
    let most = (limit as u64).saturating_add(1);
    File::open(path)?.take(most).read_to_end(&mut bytes)?;
    if bytes.len() > limit {
        return Err(io::Error::from(io::ErrorKind::FileTooLarge));
    }
    Ok(bytes)
}

/// Writes under a name nobody uses, as close as possible to the one wanted.
fn write_new(path: &Path, bytes: &[u8]) -> io::Result<PathBuf> {
    let folder = path.parent().unwrap_or(Path::new("."));
    let wanted = path.file_name().unwrap_or_default().to_string_lossy();
    fs::create_dir_all(folder)?;
    for _ in 0..ATTEMPTS {
        let taken = fs::read_dir(folder)?
            .filter_map(|entry| Some(entry.ok()?.file_name().to_string_lossy().into_owned()));
        let path = folder.join(unique_file_name(&wanted, taken));
        match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(mut file) => {
                return match file.write_all(bytes).and_then(|()| file.sync_all()) {
                    Ok(()) => Ok(path),
                    Err(error) => {
                        // Half a file is worse than none.
                        let _ = fs::remove_file(&path);
                        Err(error)
                    }
                };
            }
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error),
        }
    }
    Err(io::Error::from(io::ErrorKind::AlreadyExists))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_is_never_replaced() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("note.md");
        assert_eq!(write_new(&path, b"one").unwrap(), path);
        let second = write_new(&path, b"two").unwrap();
        assert_eq!(second, folder.path().join("note (2).md"));
        assert_eq!(fs::read(path).unwrap(), b"one");
        assert_eq!(fs::read(second).unwrap(), b"two");
    }

    #[test]
    fn a_missing_folder_is_created() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("new/export.html");
        assert_eq!(write_new(&path, b"x").unwrap(), path);
    }

    #[test]
    fn a_file_longer_than_the_limit_is_not_read() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("bookmarks.html");
        fs::write(&path, b"12345").unwrap();
        assert_eq!(read(&path, 5).unwrap(), b"12345");
        assert!(read(&path, 4).is_err());
    }
}
