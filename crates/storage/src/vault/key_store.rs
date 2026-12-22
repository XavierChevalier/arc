//! Where the key of the vault is kept between sessions.

use super::key::Key;
#[cfg(target_os = "macos")]
use apple_native_keyring_store::keychain::Store;
use keyring_core::api::CredentialStoreApi;
use keyring_core::{Entry, Error};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, PoisonError};
#[cfg(target_os = "linux")]
use zbus_secret_service_keyring_store::Store;
use zeroize::Zeroizing;

/// As users see it in the keychain of their system.
const SERVICE: &str = "Solstice passwords";

/// The store cannot be used: absent, locked, or refused by the user.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("the keychain cannot be used: {0}")]
pub struct KeyStoreError(pub String);

/// Keeps one key per vault.
pub trait KeyStore: Send {
    fn load(&self, vault: &str) -> Result<Option<Key>, KeyStoreError>;
    fn save(&self, vault: &str, key: &Key) -> Result<(), KeyStoreError>;
    fn delete(&self, vault: &str) -> Result<(), KeyStoreError>;
}

/// macOS Keychain, or the Secret Service on Linux (`gnome-keyring`, `kwallet`…).
///
/// It is looked for at each call. The keyring of a desktop may start after us, or start again, and
/// a connection made before would never work. Calls are rare: the vault remembers its key.
#[derive(Clone, Copy, Debug, Default)]
pub struct SystemKeychain;

impl SystemKeychain {
    fn entry(vault: &str) -> Result<Entry, KeyStoreError> {
        Store::new()
            .and_then(|store| store.build(SERVICE, vault, None))
            .map_err(|error| failure(&error))
    }
}

impl KeyStore for SystemKeychain {
    fn load(&self, vault: &str) -> Result<Option<Key>, KeyStoreError> {
        match Self::entry(vault)?.get_secret().map(Zeroizing::new) {
            Ok(bytes) => Key::from_bytes(&bytes)
                .map(Some)
                .ok_or_else(|| KeyStoreError("the stored key is malformed".into())),
            Err(Error::NoEntry) => Ok(None),
            Err(error) => Err(failure(&error)),
        }
    }

    fn save(&self, vault: &str, key: &Key) -> Result<(), KeyStoreError> {
        Self::entry(vault)?
            .set_secret(key.as_bytes())
            .map_err(|error| failure(&error))
    }

    fn delete(&self, vault: &str) -> Result<(), KeyStoreError> {
        match Self::entry(vault)?.delete_credential() {
            Ok(()) | Err(Error::NoEntry) => Ok(()),
            Err(error) => Err(failure(&error)),
        }
    }
}

fn failure(error: &Error) -> KeyStoreError {
    // Some variants carry the secret itself: only the message goes further.
    KeyStoreError(error.to_string())
}

/// For tests. Clones share their keys, as two connections to one keychain would.
#[derive(Clone, Debug, Default)]
pub struct MemoryKeyStore(Arc<Mutex<Memory>>);

#[derive(Debug, Default)]
struct Memory {
    keys: BTreeMap<String, Key>,
    broken: bool,
}

impl MemoryKeyStore {
    /// From now on, behaves like a system without keychain, or repairs it.
    pub fn set_broken(&self, broken: bool) {
        self.with(|memory| memory.broken = broken);
    }

    pub fn forget_everything(&self) {
        self.with(|memory| memory.keys.clear());
    }

    pub fn is_empty(&self) -> bool {
        self.with(|memory| memory.keys.is_empty())
    }

    fn with<T>(&self, work: impl FnOnce(&mut Memory) -> T) -> T {
        work(&mut self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }

    fn working<T>(&self, work: impl FnOnce(&mut Memory) -> T) -> Result<T, KeyStoreError> {
        self.with(|memory| {
            if memory.broken {
                Err(KeyStoreError("made unavailable".into()))
            } else {
                Ok(work(memory))
            }
        })
    }
}

impl KeyStore for MemoryKeyStore {
    fn load(&self, vault: &str) -> Result<Option<Key>, KeyStoreError> {
        self.working(|memory| memory.keys.get(vault).cloned())
    }

    fn save(&self, vault: &str, key: &Key) -> Result<(), KeyStoreError> {
        self.working(|memory| {
            memory.keys.insert(vault.into(), key.clone());
        })
    }

    fn delete(&self, vault: &str) -> Result<(), KeyStoreError> {
        self.working(|memory| {
            memory.keys.remove(vault);
        })
    }
}
