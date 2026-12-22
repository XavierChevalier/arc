//! A vault whose file is of no use any more: said, and never destroyed.
#![allow(clippy::unwrap_used, reason = "a helper that fails fails its test")]

use solstice_application::ports::engine::Secret;
use solstice_application::ports::storage::{
    NewCredential, PasswordVault, StorageError, VaultState,
};
use solstice_domain::ids::ProfileId;
use solstice_domain::time::Timestamp;
use solstice_storage::{MemoryKeyStore, Vault};
use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;
use tempfile::TempDir;

const ADA: ProfileId = ProfileId(1);

struct Setup {
    directory: TempDir,
    keychain: MemoryKeyStore,
}

impl Setup {
    fn new() -> Self {
        Self {
            directory: tempfile::tempdir().unwrap(),
            keychain: MemoryKeyStore::default(),
        }
    }

    fn path(&self) -> PathBuf {
        self.directory.path().join("v.db")
    }

    fn open(&self) -> Result<Vault, StorageError> {
        Vault::open(self.path(), self.keychain.clone())
    }

    fn files(&self) -> BTreeSet<String> {
        let files = fs::read_dir(self.directory.path()).unwrap();
        let names = files.map(|file| file.unwrap().file_name().into_string().unwrap());
        names.collect()
    }
}

fn credential() -> NewCredential {
    NewCredential {
        profile: ADA,
        origin: "https://bank.test".into(),
        username: "ada".into(),
        password: Secret::new("hunter2"),
        at: Timestamp(5),
    }
}

/// The keychain works: to say that it does not would send the user looking in the wrong place.
#[test]
fn a_vault_that_lost_part_of_its_file_is_not_blamed_on_the_keychain() {
    let setup = Setup::new();
    let mut vault = setup.open().unwrap();
    let other = rusqlite::Connection::open(setup.path()).unwrap();
    other.execute("DROP TABLE protection", []).unwrap();
    let state = vault.state();
    assert!(matches!(state, VaultState::Unreadable(_)), "{state:?}");
}

#[test]
fn a_damaged_vault_set_aside_leaves_its_place_to_an_empty_one() {
    let setup = Setup::new();
    let damaged = vec![b'x'; 8192];
    fs::write(setup.path(), &damaged).unwrap();
    assert!(matches!(setup.open(), Err(StorageError::Damaged(_))));

    Vault::set_aside(&setup.path());
    let mut vault = setup.open().unwrap();
    assert_eq!(vault.state(), VaultState::Ready);
    let id = vault.store(&credential()).unwrap();
    assert_eq!(vault.reveal(id).unwrap().1, Secret::new("hunter2"));
    let kept = setup.directory.path().join("v.db.unreadable");
    assert_eq!(fs::read(kept).unwrap(), damaged);
}

/// Whoever goes back to the newer version, or repairs the file, needs its key as well.
#[test]
fn a_vault_set_aside_still_opens_once_it_is_back_in_its_place() {
    let setup = Setup::new();
    let mut vault = setup.open().unwrap();
    let id = vault.store(&credential()).unwrap();
    drop(vault);
    Vault::set_aside(&setup.path());
    drop(setup.open().unwrap());

    fs::rename(setup.directory.path().join("v.db.unreadable"), setup.path()).unwrap();
    let (_, password) = setup.open().unwrap().reveal(id).unwrap();
    assert_eq!(password, Secret::new("hunter2"));
}

/// Applied to the new file, it would damage it in turn.
#[test]
fn the_journal_of_a_vault_goes_aside_with_it() {
    let setup = Setup::new();
    for suffix in ["", "-wal", "-shm"] {
        let name = format!("v.db{suffix}");
        fs::write(setup.directory.path().join(name), "x").unwrap();
    }
    Vault::set_aside(&setup.path());
    let aside = [
        "v.db.unreadable",
        "v.db-wal.unreadable",
        "v.db-shm.unreadable",
    ];
    assert_eq!(setup.files(), aside.map(String::from).into());
}
