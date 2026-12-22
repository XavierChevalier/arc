//! The secret that opens the vault, and what is done with it.

use argon2::{Algorithm, Argon2, Params, Version};
use chacha20poly1305::aead::{Aead, Payload};
use chacha20poly1305::{KeyInit, XChaCha20Poly1305, XNonce};
use solstice_application::ports::storage::StorageError;
use zeroize::Zeroizing;

const KEY_LENGTH: usize = 32;
const NONCE_LENGTH: usize = 24;
pub(super) const SALT_LENGTH: usize = 16;

/// Second recommendation of RFC 9106 for Argon2id: 64 MiB, three passes.
const MEMORY_KIB: u32 = 64 * 1024;
const PASSES: u32 = 3;

/// 256 bits, erased from memory when dropped and never shown.
#[derive(Clone, PartialEq, Eq)]
pub struct Key(Zeroizing<[u8; KEY_LENGTH]>);

impl std::fmt::Debug for Key {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Key(…)")
    }
}

impl Key {
    pub fn random() -> Result<Self, StorageError> {
        let mut bytes = Zeroizing::new([0; KEY_LENGTH]);
        fill_randomly(&mut *bytes)?;
        Ok(Self(bytes))
    }

    /// `None` unless there are exactly 32 bytes.
    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        bytes.try_into().ok().map(Zeroizing::new).map(Self)
    }

    pub fn as_bytes(&self) -> &[u8] {
        &*self.0
    }

    /// Slow on purpose, to make guessing expensive.
    pub(super) fn from_passphrase(passphrase: &str, salt: &[u8]) -> Result<Self, StorageError> {
        let failed = |error: argon2::Error| StorageError::Failed(error.to_string());
        let params = Params::new(MEMORY_KIB, PASSES, 1, Some(KEY_LENGTH)).map_err(failed)?;
        let mut bytes = Zeroizing::new([0; KEY_LENGTH]);
        Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
            .hash_password_into(passphrase.as_bytes(), salt, &mut *bytes)
            .map_err(failed)?;
        Ok(Self(bytes))
    }

    /// Encrypts `clear`. It can only be opened with the same `context`, which is not secret but
    /// cannot be changed either. The nonce comes first in the result.
    pub(super) fn seal(&self, clear: &[u8], context: &[u8]) -> Result<Vec<u8>, StorageError> {
        let mut nonce = [0; NONCE_LENGTH];
        fill_randomly(&mut nonce)?;
        let payload = Payload {
            msg: clear,
            aad: context,
        };
        let sealed = self
            .cipher()?
            .encrypt(&XNonce::from(nonce), payload)
            .map_err(|_| StorageError::Failed("encryption failed".into()))?;
        Ok([&nonce[..], &sealed].concat())
    }

    /// `None` when the key or the context differs, or when a single bit was changed.
    pub(super) fn open(&self, sealed: &[u8], context: &[u8]) -> Option<Zeroizing<Vec<u8>>> {
        let (nonce, sealed) = sealed.split_first_chunk::<NONCE_LENGTH>()?;
        let payload = Payload {
            msg: sealed,
            aad: context,
        };
        self.cipher()
            .ok()?
            .decrypt(&XNonce::from(*nonce), payload)
            .ok()
            .map(Zeroizing::new)
    }

    fn cipher(&self) -> Result<XChaCha20Poly1305, StorageError> {
        XChaCha20Poly1305::new_from_slice(self.as_bytes())
            .map_err(|_| StorageError::Failed("unusable key".into()))
    }
}

pub(super) fn fill_randomly(bytes: &mut [u8]) -> Result<(), StorageError> {
    getrandom::fill(bytes).map_err(|error| StorageError::Failed(error.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    proptest! {
        #[test]
        fn what_is_sealed_opens_with_the_same_key_and_context(
            clear: Vec<u8>, context: Vec<u8>
        ) {
            let key = Key::random().unwrap();
            let sealed = key.seal(&clear, &context).unwrap();
            prop_assert_eq!(&*key.open(&sealed, &context).unwrap(), &clear);
        }

        #[test]
        fn a_changed_bit_is_detected(clear: Vec<u8>, position: prop::sample::Index, bit in 0u8..8) {
            let key = Key::random().unwrap();
            let mut sealed = key.seal(&clear, b"context").unwrap();
            let position = position.index(sealed.len());
            sealed[position] ^= 1 << bit;
            prop_assert!(key.open(&sealed, b"context").is_none());
        }

        #[test]
        fn anything_can_be_presented_as_sealed(sealed: Vec<u8>) {
            prop_assert!(Key::random().unwrap().open(&sealed, b"").is_none());
        }
    }

    #[test]
    fn another_key_or_context_does_not_open() {
        let key = Key::random().unwrap();
        let sealed = key.seal(b"clear", b"context").unwrap();
        assert!(key.open(&sealed, b"other").is_none());
        assert!(Key::random().unwrap().open(&sealed, b"context").is_none());
    }

    #[test]
    fn sealing_twice_gives_different_bytes() {
        let key = Key::random().unwrap();
        assert_ne!(
            key.seal(b"clear", b"").unwrap(),
            key.seal(b"clear", b"").unwrap()
        );
    }

    #[test]
    fn a_key_never_shows_up_in_debug_output() {
        let key = Key::from_bytes(&[200; 32]).unwrap();
        assert!(!format!("{key:?}").contains("200"));
    }
}
