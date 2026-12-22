//! The sites that may have kept something. Chromium clears the storages it is told, one by one, and
//! cannot say which ones hold anything.
//!
//! A storage has a key: `https://shop.example/` for a site, `https://ads.example/^0https://shop.example`
//! for what it keeps when another one shows it.

use super::holders::holders;
use super::storage::directory_of;
use crate::locks::lock;
use solstice_application::ports::engine::StorageKind;
use solstice_domain::web_address::origin_of;
use std::collections::{BTreeSet, HashMap};
use std::fmt;
use std::fs::OpenOptions;
use std::io::{self, ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// One key per line, in the directory of the profile.
const LIST: &str = "Sites with storage";
/// Asks for the sites that keep nothing to leave the list, which would tell where the user went. A
/// file, so that it holds even if the browser is killed first.
const SHORTEN: &str = "Forget sites without storage";

type Keys = BTreeSet<Key>;

pub(crate) struct Sites {
    directory: PathBuf,
    known: Mutex<HashMap<StorageKind, Keys>>,
}

impl Sites {
    pub(crate) fn new(directory: PathBuf) -> Self {
        Self {
            directory,
            known: Mutex::default(),
        }
    }

    /// A document was opened that keeps things under this key, or under that of its origin.
    pub(crate) fn note(&self, storage: StorageKind, key: &str) {
        let Some(key) = Key::parse(key) else {
            return;
        };
        let mut known = lock(&self.known);
        let keys = self.keys(&mut known, storage);
        if keys.contains(&key) {
            return;
        }
        if let Err(error) = self.append(storage, &key) {
            tracing::warn!(%error, "a site will be missed when everything is cleared");
        }
        keys.insert(key);
    }

    /// The storages to clear: those of this origin, or all of them. They stay on the disk until
    /// `settle`, so that a browser killed in between still knows what is left to clear.
    pub(crate) fn take(&self, storage: StorageKind, origin: Option<&str>) -> Vec<String> {
        let mut known = lock(&self.known);
        let keys = self.keys(&mut known, storage);
        let taken = match origin.map(Key::parse) {
            None => std::mem::take(keys),
            Some(None) => Keys::new(),
            Some(Some(own)) => {
                let mut taken: Keys = keys
                    .extract_if(.., |key| key.origin == own.origin)
                    .collect();
                // It may have kept something before this list existed.
                taken.insert(own);
                taken
            }
        };
        taken.iter().map(Key::to_string).collect()
    }

    /// What was taken is cleared: nothing on the disk names it any more.
    pub(crate) fn settle(&self, storage: StorageKind) {
        let mut known = lock(&self.known);
        let keys: Vec<_> = self.keys(&mut known, storage).iter().map(line).collect();
        let Some(path) = self.path(storage) else {
            return;
        };
        if let Err(error) = std::fs::write(path, keys.concat()) {
            tracing::warn!(%error, "the names of cleared sites remain");
        }
    }

    /// Private storages are forgotten with their last page, and so are their sites.
    pub(crate) fn keep(&self, used: &[StorageKind]) {
        lock(&self.known)
            .retain(|kind, _| used.contains(kind) || matches!(kind, StorageKind::Persistent(_)));
    }

    fn keys<'a>(
        &self,
        known: &'a mut HashMap<StorageKind, Keys>,
        storage: StorageKind,
    ) -> &'a mut Keys {
        known.entry(storage).or_insert_with(|| {
            self.read(storage).unwrap_or_else(|error| {
                tracing::warn!(%error, "the sites of earlier runs are unknown");
                Keys::new()
            })
        })
    }

    fn read(&self, storage: StorageKind) -> io::Result<Keys> {
        self.path(storage)
            .map_or_else(|| Ok(Keys::new()), |path| read(&path))
    }

    fn append(&self, storage: StorageKind, key: &Key) -> io::Result<()> {
        let Some(path) = self.path(storage) else {
            return Ok(());
        };
        let mut list = OpenOptions::new().create(true).append(true).open(path)?;
        list.write_all(line(key).as_bytes())
    }

    fn path(&self, storage: StorageKind) -> Option<PathBuf> {
        directory_of(&self.directory, storage).map(|profile| profile.join(LIST))
    }
}

fn read(list: &Path) -> io::Result<Keys> {
    match std::fs::read_to_string(list) {
        Ok(list) => Ok(list.lines().filter_map(Key::parse).collect()),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(Keys::new()),
        Err(error) => Err(error),
    }
}

/// The visits are forgotten, but not what sites keep.
pub(super) fn ask_to_shorten(profile: &Path) -> io::Result<()> {
    std::fs::write(profile.join(SHORTEN), [])
}

/// To be called when Chromium does not run: see [`holders`].
pub(super) fn shorten_if_asked(profile: &Path) -> io::Result<()> {
    if !profile.join(SHORTEN).exists() {
        return Ok(());
    }
    let list = profile.join(LIST);
    let known: BTreeSet<String> = read(&list)?.iter().map(Key::to_string).collect();
    if !known.is_empty() {
        let kept: Vec<_> = holders(profile, &known)?.iter().map(line).collect();
        std::fs::write(list, kept.concat())?;
    }
    std::fs::remove_file(profile.join(SHORTEN))
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Key {
    origin: String,
    /// Which site shows it, as Chromium writes it. Empty when it shows itself.
    partition: String,
}

/// Starts the partition of a document that forgets everything when it closes.
const FLEETING: &str = "^1";

impl Key {
    /// Nothing for a document that cannot keep anything, or that is not from a site: what a local
    /// file keeps goes every time, without being noted.
    fn parse(key: &str) -> Option<Self> {
        let (origin, partition) = key.split_at(key.find('^').unwrap_or(key.len()));
        if partition.starts_with(FLEETING) {
            return None;
        }
        Some(Self {
            origin: origin_of(origin)?,
            partition: partition.to_owned(),
        })
    }
}

fn line(key: &impl fmt::Display) -> String {
    format!("{key}\n")
}

impl fmt::Display for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.origin, self.partition)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use solstice_domain::ids::ProfileId;
    use tempfile::TempDir;

    const PROFILE: StorageKind = StorageKind::Persistent(ProfileId(1));
    const PRIVATE: StorageKind = StorageKind::Ephemeral(ProfileId(1));

    fn place() -> TempDir {
        let place = tempfile::tempdir().unwrap();
        std::fs::create_dir(place.path().join("profile-1")).unwrap();
        place
    }

    fn sites(place: &TempDir) -> Sites {
        Sites::new(place.path().to_owned())
    }

    #[test]
    fn sites_of_an_earlier_run_are_known() {
        let place = place();
        let earlier = sites(&place);
        earlier.note(PROFILE, "https://shop.example/basket");
        earlier.note(PROFILE, "https://shop.example");
        sites(&place).note(PROFILE, "http://127.0.0.1:8080");
        assert_eq!(
            sites(&place).take(PROFILE, None),
            ["http://127.0.0.1:8080/", "https://shop.example/"]
        );
    }

    #[test]
    fn a_document_that_cannot_keep_anything_is_not_a_site() {
        let sites = sites(&place());
        let fleeting = "https://ads.example/^112^234";
        for origin in ["", "null", "://", "about:blank", fleeting] {
            sites.note(PROFILE, origin);
        }
        assert!(sites.take(PROFILE, None).is_empty());
    }

    #[test]
    fn a_local_file_is_not_a_site() {
        let sites = sites(&place());
        sites.note(PROFILE, "file://");
        sites.note(PROFILE, "file:///home/ada/taxes.html");
        assert!(sites.take(PROFILE, None).is_empty());
    }

    #[test]
    fn private_sites_are_forgotten_with_their_last_page_and_never_written() {
        let place = place();
        let sites = sites(&place);
        sites.note(PRIVATE, "https://shop.example");
        let written = std::fs::read_dir(place.path().join("profile-1")).unwrap();
        assert_eq!(written.count(), 0);
        sites.keep(&[PRIVATE]);
        assert_eq!(sites.take(PRIVATE, None), ["https://shop.example/"]);
        sites.note(PRIVATE, "https://shop.example");
        sites.keep(&[PROFILE]);
        assert!(sites.take(PRIVATE, None).is_empty());
    }

    #[test]
    fn sites_leave_the_disk_once_they_are_cleared_and_not_before() {
        let place = place();
        let cleared = sites(&place);
        cleared.note(PROFILE, "https://shop.example");
        cleared.take(PROFILE, None);
        cleared.note(PROFILE, "https://news.example");
        let later = sites(&place).take(PROFILE, None);
        assert_eq!(later, ["https://news.example/", "https://shop.example/"]);
        cleared.settle(PROFILE);
        assert_eq!(sites(&place).take(PROFILE, None), ["https://news.example/"]);
    }

    #[test]
    fn one_site_goes_with_what_it_kept_inside_others_and_nothing_else() {
        let sites = sites(&place());
        let framed = "https://shop.example/^0https://news.example";
        let around = "https://news.example/^0https://shop.example";
        for key in ["https://shop.example", framed, around] {
            sites.note(PROFILE, key);
        }
        let taken = sites.take(PROFILE, Some("https://shop.example"));
        assert_eq!(taken, ["https://shop.example/", framed]);
        assert_eq!(sites.take(PROFILE, None), [around]);
    }

    #[test]
    fn sites_that_keep_nothing_leave_the_list_when_asked_and_only_then() {
        let place = place();
        let profile = place.path().join("profile-1");
        for origin in ["https://shop.example", "https://news.example"] {
            sites(&place).note(PROFILE, origin);
        }
        std::fs::write(profile.join("LocalStorage"), "https://shop.example/").unwrap();
        shorten_if_asked(&profile).unwrap();
        assert_eq!(sites(&place).take(PROFILE, None).len(), 2);
        ask_to_shorten(&profile).unwrap();
        shorten_if_asked(&profile).unwrap();
        assert_eq!(sites(&place).take(PROFILE, None), ["https://shop.example/"]);
        sites(&place).note(PROFILE, "https://news.example");
        shorten_if_asked(&profile).unwrap();
        assert_eq!(sites(&place).take(PROFILE, None).len(), 2);
    }

    #[test]
    fn a_site_that_was_never_noted_is_cleared_when_asked() {
        let taken = sites(&place()).take(PROFILE, Some("https://shop.example"));
        assert_eq!(taken, ["https://shop.example/"]);
    }
}
