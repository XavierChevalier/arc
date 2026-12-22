//! Passwords are safe at rest, and never lost silently.
#![allow(clippy::unwrap_used, reason = "a helper that fails fails its test")]

use solstice_application::ports::engine::Secret;
use solstice_application::ports::storage::{NewCredential, PasswordVault, VaultError, VaultState};
use solstice_domain::ids::{CredentialId, ProfileId};
use solstice_domain::time::Timestamp;
use solstice_storage::{Key, KeyStore, KeyStoreError, MemoryKeyStore, Vault};
use std::fs;
use tempfile::TempDir;

const ADA: ProfileId = ProfileId(1);
const BOB: ProfileId = ProfileId(2);
const ORIGIN: &str = "https://bank.test";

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

    /// Each call is a new session on the same files.
    fn open(&self) -> Vault {
        Vault::open(self.directory.path().join("v.db"), self.keychain.clone()).unwrap()
    }

    fn database(&self) -> rusqlite::Connection {
        rusqlite::Connection::open(self.directory.path().join("v.db")).unwrap()
    }
}

/// Answers, but takes nothing more.
struct FullKeychain;

impl KeyStore for FullKeychain {
    fn load(&self, _vault: &str) -> Result<Option<Key>, KeyStoreError> {
        Ok(None)
    }

    fn save(&self, _vault: &str, _key: &Key) -> Result<(), KeyStoreError> {
        Err(KeyStoreError("full".into()))
    }

    fn delete(&self, _vault: &str) -> Result<(), KeyStoreError> {
        Ok(())
    }
}

fn credential(username: &str, password: &str) -> NewCredential {
    NewCredential {
        profile: ADA,
        origin: ORIGIN.into(),
        username: username.into(),
        password: Secret::new(password),
        at: Timestamp(5),
    }
}

fn reveal(vault: &mut Vault, id: CredentialId) -> String {
    vault.reveal(id).unwrap().1.reveal().to_owned()
}

#[test]
fn a_password_comes_back_in_a_later_session() {
    let setup = Setup::new();
    let id = setup.open().store(&credential("ada", "hunter2")).unwrap();
    let mut vault = setup.open();
    let (summary, password) = vault.reveal(id).unwrap();
    assert_eq!(password.reveal(), "hunter2");
    assert_eq!(summary.username, "ada");
    assert_eq!(vault.list(ADA).unwrap(), [summary]);
}

#[test]
fn passwords_cannot_be_read_in_the_files() {
    let setup = Setup::new();
    let mut vault = setup.open();
    vault.store(&credential("ada", "correct horse")).unwrap();
    for file in fs::read_dir(setup.directory.path()).unwrap() {
        let bytes = fs::read(file.unwrap().path()).unwrap();
        assert!(!String::from_utf8_lossy(&bytes).contains("correct horse"));
    }
}

/// While the browser runs: closing the database would tidy up.
#[test]
fn what_was_deleted_is_in_no_file_any_more() {
    let erasures: [fn(&mut Vault, CredentialId); 3] = [
        |vault, id| vault.delete(id).unwrap(),
        |vault, _| vault.delete_profile(ADA).unwrap(),
        |vault, _| vault.reset().unwrap(),
    ];
    for erase in erasures {
        let setup = Setup::new();
        let mut vault = setup.open();
        let id = vault.store(&credential("lovelace", "x")).unwrap();
        erase(&mut vault, id);
        for file in fs::read_dir(setup.directory.path()).unwrap() {
            let path = file.unwrap().path();
            let bytes = fs::read(&path).unwrap();
            let text = String::from_utf8_lossy(&bytes);
            for trace in ["lovelace", "bank.test"] {
                assert!(!text.contains(trace), "{} tells {trace}", path.display());
            }
        }
    }
}

#[test]
fn saving_again_replaces_the_password() {
    let setup = Setup::new();
    let mut vault = setup.open();
    let first = vault.store(&credential("ada", "old")).unwrap();
    let second = vault.store(&credential("ada", "new")).unwrap();
    assert_eq!(first, second);
    assert_eq!(reveal(&mut vault, first), "new");
    assert_eq!(vault.list(ADA).unwrap().len(), 1);
}

#[test]
fn a_password_moved_to_another_site_is_refused() {
    let setup = Setup::new();
    let id = setup.open().store(&credential("ada", "hunter2")).unwrap();
    for change in [
        "origin = 'https://evil.test'",
        "username = 'eve'",
        "profile = 2",
    ] {
        let copy = Setup {
            directory: tempfile::tempdir().unwrap(),
            keychain: setup.keychain.clone(),
        };
        setup
            .database()
            .execute(
                "VACUUM INTO ?1",
                [copy.directory.path().join("v.db").to_str()],
            )
            .unwrap();
        copy.database()
            .execute(&format!("UPDATE credentials SET {change}"), [])
            .unwrap();
        assert_eq!(
            copy.open().reveal(id).err(),
            Some(VaultError::Tampered),
            "{change}"
        );
    }
}

#[test]
fn profiles_keep_their_passwords_apart() {
    let setup = Setup::new();
    let mut vault = setup.open();
    vault.store(&credential("ada", "1")).unwrap();
    let theirs = NewCredential {
        profile: BOB,
        ..credential("bob", "2")
    };
    let theirs = vault.store(&theirs).unwrap();
    assert_eq!(vault.list(BOB).unwrap()[0].username, "bob");
    vault.delete_profile(ADA).unwrap();
    assert!(vault.list(ADA).unwrap().is_empty());
    assert_eq!(reveal(&mut vault, theirs), "2");
}

#[test]
fn a_deleted_password_is_gone() {
    let setup = Setup::new();
    let mut vault = setup.open();
    let id = vault.store(&credential("ada", "x")).unwrap();
    vault.delete(id).unwrap();
    assert_eq!(vault.reveal(id).err(), Some(VaultError::NotFound));
    assert_eq!(vault.delete(id).err(), Some(VaultError::NotFound));
}

#[test]
fn without_keychain_passwords_are_refused_until_a_passphrase_is_chosen() {
    let setup = Setup::new();
    setup.keychain.set_broken(true);
    let mut vault = setup.open();
    assert_eq!(vault.state(), VaultState::NoKeychain);
    let refused = vault.store(&credential("ada", "x"));
    assert_eq!(refused.err(), Some(VaultError::NoKeychain));
    assert!(vault.list(ADA).unwrap().is_empty());

    vault
        .set_passphrase(&Secret::new("a long sentence"))
        .unwrap();
    let id = vault.store(&credential("ada", "x")).unwrap();
    assert_eq!(reveal(&mut vault, id), "x");
}

#[test]
fn a_vault_with_a_passphrase_is_locked_at_the_start_of_a_session() {
    let setup = Setup::new();
    let mut vault = setup.open();
    let id = vault.store(&credential("ada", "x")).unwrap();
    vault
        .set_passphrase(&Secret::new("a long sentence"))
        .unwrap();
    assert!(
        setup.keychain.is_empty(),
        "the keychain could still open it"
    );

    let mut vault = setup.open();
    assert_eq!(vault.state(), VaultState::Locked);
    assert_eq!(vault.reveal(id).err(), Some(VaultError::Locked));
    let wrong = vault.unlock(&Secret::new("a wrong sentence"));
    assert_eq!(wrong.err(), Some(VaultError::WrongPassphrase));

    vault.unlock(&Secret::new("a long sentence")).unwrap();
    assert_eq!(reveal(&mut vault, id), "x");
    vault.lock();
    assert_eq!(vault.state(), VaultState::Locked);
}

#[test]
fn a_short_passphrase_is_refused() {
    let setup = Setup::new();
    let refused = setup.open().set_passphrase(&Secret::new("short"));
    assert_eq!(refused.err(), Some(VaultError::WeakPassphrase));
}

#[test]
fn a_key_that_disappeared_is_reported_and_never_replaced_in_silence() {
    let setup = Setup::new();
    let id = setup.open().store(&credential("ada", "x")).unwrap();
    setup.keychain.forget_everything();

    let mut vault = setup.open();
    assert_eq!(vault.state(), VaultState::KeyLost);
    let refused = vault.store(&credential("bob", "y"));
    assert_eq!(refused.err(), Some(VaultError::KeyLost));
    assert_eq!(vault.reveal(id).err(), Some(VaultError::KeyLost));
    assert!(setup.keychain.is_empty());

    vault.reset().unwrap();
    assert_eq!(vault.state(), VaultState::Ready);
    assert!(vault.list(ADA).unwrap().is_empty());
    vault.store(&credential("bob", "y")).unwrap();
}

#[test]
fn a_keychain_that_stops_answering_is_not_taken_for_a_lost_key() {
    let setup = Setup::new();
    let id = setup.open().store(&credential("ada", "x")).unwrap();
    setup.keychain.set_broken(true);
    let mut vault = setup.open();
    assert_eq!(vault.state(), VaultState::NoKeychain);
    let refused = vault.set_passphrase(&Secret::new("a long sentence"));
    assert_eq!(refused.err(), Some(VaultError::NoKeychain));

    setup.keychain.set_broken(false);
    assert_eq!(reveal(&mut vault, id), "x");
}

#[test]
fn two_vaults_share_a_keychain_without_sharing_a_key() {
    let first = Setup::new();
    let second = Setup {
        directory: tempfile::tempdir().unwrap(),
        keychain: first.keychain.clone(),
    };
    let id = first.open().store(&credential("ada", "1")).unwrap();
    second.open().store(&credential("ada", "2")).unwrap();
    second.open().reset().unwrap();
    assert_eq!(reveal(&mut first.open(), id), "1");
}

/// It could never be read again.
#[test]
fn a_password_whose_key_the_keychain_does_not_keep_is_refused() {
    let setup = Setup::new();
    let path = setup.directory.path().join("v.db");
    let mut vault = Vault::open(path, FullKeychain).unwrap();
    let refused = vault.store(&credential("ada", "x"));
    assert_eq!(refused.err(), Some(VaultError::NoKeychain));
    assert_eq!(vault.list(ADA).unwrap(), []);
}

#[test]
fn a_password_saved_right_after_everything_was_erased_comes_back_later() {
    let setup = Setup::new();
    let mut vault = setup.open();
    vault.store(&credential("ada", "x")).unwrap();
    vault.reset().unwrap();
    assert!(setup.keychain.is_empty(), "its key goes too");
    let id = vault.store(&credential("ada", "y")).unwrap();
    drop(vault);
    assert_eq!(reveal(&mut setup.open(), id), "y");
}

#[test]
fn erasing_everything_forgets_the_passphrase() {
    let setup = Setup::new();
    let mut vault = setup.open();
    vault
        .set_passphrase(&Secret::new("a long sentence"))
        .unwrap();
    vault.store(&credential("ada", "x")).unwrap();
    vault.reset().unwrap();
    drop(vault);
    assert_eq!(setup.open().state(), VaultState::Ready);
}

#[test]
fn the_key_of_another_vault_is_not_taken_for_the_right_one() {
    let setup = Setup::new();
    setup.open().store(&credential("ada", "x")).unwrap();
    let name = |setup: &Setup| -> String {
        let sql = "SELECT vault FROM protection";
        setup
            .database()
            .query_row(sql, [], |row| row.get(0))
            .unwrap()
    };
    let other = Setup {
        directory: tempfile::tempdir().unwrap(),
        keychain: setup.keychain.clone(),
    };
    other.open().store(&credential("ada", "y")).unwrap();
    let renamed = "UPDATE protection SET vault = ?1";
    setup.database().execute(renamed, [name(&other)]).unwrap();
    assert_eq!(setup.open().state(), VaultState::KeyLost);
}

#[test]
fn the_keychain_is_not_asked_again_once_it_gave_the_key() {
    let setup = Setup::new();
    let id = setup.open().store(&credential("ada", "x")).unwrap();
    let mut vault = setup.open();
    assert_eq!(vault.state(), VaultState::Ready);
    setup.keychain.set_broken(true);
    assert_eq!(reveal(&mut vault, id), "x");
}

/// Otherwise one table of common passphrases would open every vault.
#[test]
fn the_same_passphrase_protects_two_vaults_differently() {
    let salts = [(); 2].map(|()| {
        let setup = Setup::new();
        let passphrase = Secret::new("a long sentence");
        setup.open().set_passphrase(&passphrase).unwrap();
        let sql = "SELECT salt FROM protection";
        let salt: Vec<u8> = setup
            .database()
            .query_row(sql, [], |row| row.get(0))
            .unwrap();
        salt
    });
    assert_ne!(salts[0], salts[1]);
}

#[test]
fn a_passphrase_of_eight_characters_is_long_enough() {
    let mut vault = Setup::new().open();
    let short = vault.set_passphrase(&Secret::new("seven.."));
    assert_eq!(short.err(), Some(VaultError::WeakPassphrase));
    vault.set_passphrase(&Secret::new("eight...")).unwrap();
}
