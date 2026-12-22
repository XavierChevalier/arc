use super::{Answer, Answers, Files, Records, Safe};
use solstice_application::AskId;
use solstice_application::effect::{FileRequest, HistoryRequest, VaultRequest};
use solstice_application::event::StorageEvent;
use solstice_application::ports::engine::Secret;
use solstice_application::ports::storage::{
    HistoryDeletion, HistoryQuery, NewCredential, PasswordVault, StorageError, VaultError,
    VaultState, Visit,
};
use solstice_domain::geometry::Size;
use solstice_domain::ids::{CredentialId, ProfileId};
use solstice_domain::time::Timestamp;
use solstice_platform::UserFolders;
use solstice_storage::{FileAssets, MemoryKeyStore, SqliteHistory, Vault};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::Receiver;
use std::time::Duration;
use tempfile::TempDir;

const ASK: AskId = AskId(7);
/// Far more than any test needs: only a failure takes that long.
const LIMIT: Duration = Duration::from_secs(20);

fn answers() -> (Answers, Receiver<Answer>) {
    Answers::new(Arc::new(|| {}))
}

fn next(answers: &Receiver<Answer>) -> StorageEvent {
    match answers.recv_timeout(LIMIT).unwrap() {
        Answer::Storage(event) => event,
        other => panic!("unexpected answer: {other:?}"),
    }
}

#[test]
fn a_recorded_visit_is_found_again() {
    let (answers, received) = answers();
    let records = Records::new(SqliteHistory::in_memory().unwrap(), None, answers).unwrap();
    records.request(HistoryRequest::Record(Visit {
        profile: ProfileId(1),
        url: "https://example.com/".into(),
        title: "Example".into(),
        at: Timestamp(5),
    }));
    let query = HistoryQuery {
        profile: ProfileId(1),
        text: "exam".into(),
        limit: 10,
        after: None,
    };
    records.request(HistoryRequest::Search { ask: ASK, query });
    let StorageEvent::HistoryFound { ask, page } = next(&received) else {
        panic!("the result of the search");
    };
    assert_eq!((ask, page.entries.len()), (ASK, 1));
}

#[test]
fn a_history_that_could_not_be_cleared_says_so() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("history.db");
    let history = SqliteHistory::open(&path).unwrap();
    let (answers, received) = answers();
    let records = Records::new(history, None, answers).unwrap();
    for entry in std::fs::read_dir(directory.path()).unwrap() {
        std::fs::write(entry.unwrap().path(), "the disk is failing").unwrap();
    }
    records.request(HistoryRequest::Delete {
        profile: ProfileId(1),
        what: HistoryDeletion::Everything,
    });
    assert!(matches!(next(&received), StorageEvent::HistoryRefused(_)));
}

/// The user would believe that their history is gone, and find all of it at the next launch.
#[test]
fn clearing_what_is_only_in_memory_does_not_pass_for_clearing_the_history() {
    let trouble = StorageError::TooRecent("history.db".into());
    let (answers, received) = answers();
    let memory = SqliteHistory::in_memory().unwrap();
    let records = Records::new(memory, Some(trouble.clone()), answers).unwrap();
    records.request(HistoryRequest::Delete {
        profile: ProfileId(1),
        what: HistoryDeletion::Everything,
    });
    assert_eq!(next(&received), StorageEvent::HistoryRefused(trouble));
}

fn safe(store: Option<MemoryKeyStore>) -> (Safe, Receiver<Answer>, TempDir) {
    let (answers, received) = answers();
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("passwords.db");
    let place = path.clone();
    let open = move || match &store {
        Some(store) => Vault::open(&place, store.clone()),
        None => Err(StorageError::Failed("no disk".into())),
    };
    let safe = Safe::new(path, open, answers).unwrap();
    (safe, received, directory)
}

/// What the vault says of itself, and whose passwords it lists.
fn content(answers: &Receiver<Answer>) -> (VaultState, Vec<String>) {
    match next(answers) {
        StorageEvent::VaultChanged { state, credentials } => {
            let names = credentials.into_iter().map(|known| known.username);
            (state, names.collect())
        }
        other => panic!("not a content: {other:?}"),
    }
}

fn credential(profile: ProfileId) -> NewCredential {
    NewCredential {
        profile,
        origin: "https://example.com".into(),
        username: "ada".into(),
        password: Secret::new("lovelace"),
        at: Timestamp(5),
    }
}

#[test]
fn a_change_of_the_passwords_is_followed_by_those_of_every_profile() {
    let (safe, received, _directory) = safe(Some(MemoryKeyStore::default()));
    let profiles = vec![ProfileId(1), ProfileId(2)];
    for profile in &profiles {
        let store = VaultRequest::Store(credential(*profile));
        safe.request(store, profiles.clone());
    }
    next(&received);
    let StorageEvent::VaultChanged { state, credentials } = next(&received) else {
        panic!("the new content");
    };
    assert_eq!(state, VaultState::Ready);
    let owners: Vec<_> = credentials.iter().map(|summary| summary.profile).collect();
    assert_eq!(owners, profiles);

    let (ask, credential) = (ASK, credentials[0].id);
    let password = Secret::new("lovelace");
    let compare = VaultRequest::Compare {
        ask,
        credential,
        password: password.clone(),
    };
    safe.request(compare, profiles.clone());
    let same = true;
    assert_eq!(
        next(&received),
        StorageEvent::PasswordCompared { ask, same }
    );
    safe.request(VaultRequest::Reveal { ask, credential }, profiles);
    let StorageEvent::PasswordRevealed {
        password: revealed, ..
    } = next(&received)
    else {
        panic!("the password");
    };
    assert_eq!(revealed, password);
}

#[test]
fn a_vault_that_does_not_open_says_so_at_every_request() {
    let (safe, received, _directory) = safe(None);
    for _ in 0..2 {
        safe.request(VaultRequest::Refresh, Vec::new());
        let (state, _) = content(&received);
        assert!(matches!(state, VaultState::Unreadable(_)), "{state:?}");
    }
}

#[test]
fn a_request_to_an_open_vault_that_fails_is_a_refusal() {
    let (safe, received, _directory) = safe(Some(MemoryKeyStore::default()));
    let delete = VaultRequest::Delete(CredentialId(404));
    safe.request(delete, Vec::new());
    assert_eq!(
        next(&received),
        StorageEvent::VaultRefused(VaultError::NotFound)
    );
}

#[test]
fn a_vault_that_cannot_be_opened_can_start_afresh_and_its_file_is_kept() {
    let (safe, received, directory) = safe(Some(MemoryKeyStore::default()));
    let file = directory.path().join("passwords.db");
    std::fs::write(&file, vec![b'x'; 8_192]).unwrap();
    let profiles = vec![ProfileId(1)];
    safe.request(VaultRequest::Refresh, profiles.clone());
    let name = "passwords.db".to_owned();
    let damaged = VaultState::Unreadable(StorageError::Damaged(name));
    assert_eq!(content(&received), (damaged, Vec::new()));

    safe.request(VaultRequest::Reset, profiles.clone());
    assert_eq!(content(&received), (VaultState::Ready, Vec::new()));
    let store = VaultRequest::Store(credential(ProfileId(1)));
    safe.request(store, profiles);
    let saved = (VaultState::Ready, vec!["ada".to_owned()]);
    assert_eq!(content(&received), saved);
    let kept = std::fs::read(directory.path().join("passwords.db.unreadable"));
    assert_eq!(kept.unwrap(), vec![b'x'; 8_192]);
}

/// A new file would not fit on it either.
#[test]
fn a_full_disk_does_not_send_the_passwords_aside() {
    let (answers, received) = answers();
    let directory = tempfile::tempdir().unwrap();
    let file = directory.path().join("passwords.db");
    std::fs::write(&file, "every password").unwrap();
    let open = || Err(StorageError::DiskFull);
    let safe = Safe::new(file.clone(), open, answers).unwrap();
    safe.request(VaultRequest::Reset, Vec::new());
    let full = VaultState::Unreadable(StorageError::DiskFull);
    assert_eq!(content(&received), (full, Vec::new()));
    assert_eq!(std::fs::read(file).unwrap(), b"every password");
}

/// Writes a vault with one password, and gives what is in its file.
fn saved_vault(file: &Path, store: &MemoryKeyStore) -> Vec<u8> {
    let mut vault = Vault::open(file, store.clone()).unwrap();
    vault.store(&credential(ProfileId(1))).unwrap();
    drop(vault);
    std::fs::read(file).unwrap()
}

/// The first page tells which tables there are: without the others, the file still opens.
fn damage(file: &Path, mut bytes: Vec<u8>) {
    const PAGE: usize = 4_096;
    bytes[PAGE..].fill(7);
    std::fs::write(file, bytes).unwrap();
}

/// An empty list would tell the user that every password is gone.
#[test]
fn passwords_that_cannot_be_read_are_a_failure_and_not_an_empty_list() {
    let store = MemoryKeyStore::default();
    let (safe, received, directory) = safe(Some(store.clone()));
    let file = directory.path().join("passwords.db");
    damage(&file, saved_vault(&file, &store));
    safe.request(VaultRequest::Refresh, vec![ProfileId(1)]);
    let (state, _) = content(&received);
    assert!(matches!(state, VaultState::Unreadable(_)), "{state:?}");

    safe.request(VaultRequest::Reset, vec![ProfileId(1)]);
    assert_eq!(content(&received), (VaultState::Ready, Vec::new()));
}

#[test]
fn a_vault_put_back_from_a_copy_opens_when_it_is_tried_again() {
    let store = MemoryKeyStore::default();
    let (safe, received, directory) = safe(Some(store.clone()));
    let file = directory.path().join("passwords.db");
    let copy = saved_vault(&file, &store);
    damage(&file, copy.clone());
    safe.request(VaultRequest::Refresh, vec![ProfileId(1)]);
    let (state, _) = content(&received);
    assert!(matches!(state, VaultState::Unreadable(_)), "{state:?}");

    std::fs::remove_file(&file).unwrap();
    std::fs::write(&file, copy).unwrap();
    safe.request(VaultRequest::Refresh, vec![ProfileId(1)]);
    let found = (VaultState::Ready, vec!["ada".to_owned()]);
    assert_eq!(content(&received), found);
}

struct Office {
    files: Files,
    answers: Receiver<Answer>,
    directory: TempDir,
}

impl Office {
    fn new() -> Self {
        let directory = tempfile::tempdir().unwrap();
        let (sender, answers) = answers();
        let folders = UserFolders {
            home: directory.path().into(),
            downloads: directory.path().join("Downloads"),
            pictures: directory.path().join("Pictures"),
        };
        let assets = FileAssets::open(directory.path().join("assets")).unwrap();
        Self {
            files: Files::new(assets, folders, directory.path().join("importing"), sender).unwrap(),
            answers,
            directory,
        }
    }

    fn ask(&self, request: FileRequest) -> StorageEvent {
        self.files.request(request, self.path("Downloads"));
        next(&self.answers)
    }

    fn path(&self, name: &str) -> PathBuf {
        self.directory.path().join(name)
    }
}

#[test]
fn a_capture_goes_to_the_pictures_or_with_the_downloads() {
    let office = Office::new();
    let write = || FileRequest::WritePicture {
        ask: ASK,
        file_name: "a/../capture.png".into(),
        png: Arc::from(*b"png"),
    };
    let folder_of = |event: StorageEvent| match event {
        StorageEvent::FileWritten { path, .. } => path.parent().map(PathBuf::from),
        other => panic!("not written: {other:?}"),
    };
    assert_eq!(
        folder_of(office.ask(write())),
        Some(office.path("Downloads"))
    );
    std::fs::create_dir(office.path("Pictures")).unwrap();
    assert_eq!(
        folder_of(office.ask(write())),
        Some(office.path("Pictures"))
    );
}

#[test]
fn only_images_are_kept_for_boards() {
    let office = Office::new();
    let store = |bytes: Vec<u8>| FileRequest::StoreAsset {
        ask: ASK,
        bytes: bytes.into(),
    };
    let picture = crate::pictures::testing::png(30, 20, [1, 2, 3, 255]);
    let StorageEvent::AssetStored { size, .. } = office.ask(store(picture)) else {
        panic!("the image was refused");
    };
    assert_eq!(size, Size::new(30.0, 20.0));
    let refused = office.ask(store(b"<html>".to_vec()));
    assert!(matches!(
        refused,
        StorageEvent::FileRefused { ask: ASK, .. }
    ));
}

#[test]
fn a_missing_file_is_answered_too() {
    let office = Office::new();
    let path = office.path("nothing.html");
    let read = FileRequest::Read {
        ask: ASK,
        path,
        limit: 10,
    };
    assert!(matches!(
        office.ask(read),
        StorageEvent::FileRefused { ask: ASK, .. }
    ));
}

#[test]
fn a_file_that_is_not_from_a_browser_is_refused_and_no_copy_of_it_stays() {
    let office = Office::new();
    let path = office.path("History");
    std::fs::write(&path, "not a database").unwrap();
    let refused = office.ask(FileRequest::ReadBrowser { ask: ASK, path });
    assert!(matches!(
        refused,
        StorageEvent::FileRefused { ask: ASK, .. }
    ));
    let copies = std::fs::read_dir(office.path("importing"));
    assert_eq!(copies.map_or(0, Iterator::count), 0);
}
