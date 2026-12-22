//! The promises themselves.

use solstice_storage::{Key, KeyStore};

const VAULT: &str = "0f3a";

pub(crate) trait Keychain {
    fn keys(&self) -> &dyn KeyStore;

    /// From now on it is locked, and nobody is there to open it.
    fn shut(&self);
}

/// Each letter gives another key.
fn key(letter: u8) -> Key {
    Key::from_bytes(&[letter; 32]).unwrap()
}

pub(crate) fn a_saved_key_comes_back(keychain: &dyn Keychain) {
    let keys = keychain.keys();
    keys.save(VAULT, &key(b'a')).unwrap();
    assert_eq!(keys.load(VAULT), Ok(Some(key(b'a'))));
}

pub(crate) fn a_key_nobody_saved_is_absent_and_not_an_error(keychain: &dyn Keychain) {
    assert_eq!(keychain.keys().load(VAULT), Ok(None));
}

pub(crate) fn a_key_saved_again_replaces_the_first(keychain: &dyn Keychain) {
    let keys = keychain.keys();
    keys.save(VAULT, &key(b'a')).unwrap();
    keys.save(VAULT, &key(b'b')).unwrap();
    assert_eq!(keys.load(VAULT), Ok(Some(key(b'b'))));
}

pub(crate) fn a_deleted_key_is_absent(keychain: &dyn Keychain) {
    let keys = keychain.keys();
    keys.save(VAULT, &key(b'a')).unwrap();
    keys.delete(VAULT).unwrap();
    assert_eq!(keys.load(VAULT), Ok(None));
}

pub(crate) fn deleting_a_key_nobody_saved_is_no_error(keychain: &dyn Keychain) {
    assert_eq!(keychain.keys().delete(VAULT), Ok(()));
}

pub(crate) fn each_vault_has_its_own_key(keychain: &dyn Keychain) {
    let keys = keychain.keys();
    keys.save(VAULT, &key(b'a')).unwrap();
    keys.save("another", &key(b'b')).unwrap();
    keys.delete("another").unwrap();
    assert_eq!(keys.load(VAULT), Ok(Some(key(b'a'))));
}

/// Taken for an absence, it would make a vault full of passwords look lost.
pub(crate) fn a_shut_keychain_is_an_error_and_not_an_absence(keychain: &dyn Keychain) {
    let keys = keychain.keys();
    keys.save(VAULT, &key(b'a')).unwrap();
    keychain.shut();
    assert!(keys.load(VAULT).is_err());
    assert!(keys.save(VAULT, &key(b'b')).is_err());
    assert!(keys.delete(VAULT).is_err());
}
