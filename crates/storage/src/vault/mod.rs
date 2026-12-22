//! Saved passwords.
//!
//! Each password is encrypted under one random key, which never touches the disk in clear: the
//! keychain of the system holds it, or it is itself encrypted under a passphrase. Addresses and
//! usernames are readable by whoever can read the user's files; altering them is detected.

mod key;
mod key_store;
mod protection;

pub use key::Key;
pub use key_store::{KeyStore, KeyStoreError, MemoryKeyStore, SystemKeychain};

use crate::database;
use protection::Protection;
use rusqlite::{Connection, OptionalExtension, Row, params};
use solstice_application::ports::engine::Secret;
use solstice_application::ports::storage::{
    NewCredential, PasswordVault, StorageError, VaultError, VaultState,
};
use solstice_domain::credentials::CredentialSummary;
use solstice_domain::ids::{CredentialId, ProfileId};
use solstice_domain::time::Timestamp;
use std::path::{Path, PathBuf};

const MIGRATIONS: [&str; 1] = [include_str!("schema.sql")];
const SHORTEST_PASSPHRASE: usize = 8;

/// Talks to the keychain, which may ask the user: keep it away from the interface thread.
pub struct Vault {
    connection: Connection,
    path: PathBuf,
    key_store: Box<dyn KeyStore>,
    /// Kept once obtained: some keychains ask the user each time.
    key: Option<Key>,
}

impl std::fmt::Debug for Vault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Vault")
            .field("path", &self.path)
            .finish_non_exhaustive()
    }
}

/// Lets the functions of this module use `?` on both kinds of errors.
enum Failure {
    Vault(VaultError),
    Sql(rusqlite::Error),
}

impl From<rusqlite::Error> for Failure {
    fn from(error: rusqlite::Error) -> Self {
        Self::Sql(error)
    }
}

impl From<VaultError> for Failure {
    fn from(error: VaultError) -> Self {
        Self::Vault(error)
    }
}

impl From<StorageError> for Failure {
    fn from(error: StorageError) -> Self {
        Self::Vault(error.into())
    }
}

impl Vault {
    /// Never replaces a damaged file by itself: passwords are not ours to give up on.
    pub fn open(
        path: impl Into<PathBuf>,
        key_store: impl KeyStore + 'static,
    ) -> Result<Self, StorageError> {
        let path = path.into();
        Ok(Self {
            connection: database::open(&path, &MIGRATIONS)?,
            path,
            key_store: Box::new(key_store),
            key: None,
        })
    }

    /// Makes room for a new vault where one cannot be used. The file keeps its content under
    /// another name, and its key stays in the keychain: someone may still repair it. The vault
    /// must be closed.
    pub fn set_aside(path: &Path) {
        database::set_aside(path, "unreadable");
    }

    fn describe(&self, failure: Failure) -> VaultError {
        match failure {
            Failure::Vault(error) => error,
            Failure::Sql(error) => database::failure(&self.path, &error).into(),
        }
    }

    fn is_empty(&self) -> rusqlite::Result<bool> {
        self.connection
            .query_row("SELECT NOT EXISTS (SELECT 1 FROM credentials)", [], |row| {
                row.get(0)
            })
    }

    /// `None` when the vault has no key yet and one can be created.
    fn existing_key(&self) -> Result<Option<Key>, Failure> {
        if let Some(key) = &self.key {
            return Ok(Some(key.clone()));
        }
        let protection = Protection::read(&self.connection)?;
        if protection.has_passphrase() {
            return Err(VaultError::Locked.into());
        }
        let found = self.key_store.load(&protection.vault);
        let found = found.map_err(|error| no_keychain(&error))?;
        match found {
            Some(key) if protection.accepts(&key) => Ok(Some(key)),
            None if self.is_empty()? => Ok(None),
            _ => Err(VaultError::KeyLost.into()),
        }
    }

    /// The key to encrypt with, created on first use.
    fn working_key(&mut self) -> Result<Key, Failure> {
        let key = if let Some(key) = self.existing_key()? {
            key
        } else {
            let key = Key::random()?;
            let vault = Protection::read(&self.connection)?.vault;
            let saved = self.key_store.save(&vault, &key);
            saved.map_err(|error| no_keychain(&error))?;
            key
        };
        if self.key.is_none() {
            protection::trust_keychain(&self.connection, &key)?;
            self.key = Some(key.clone());
        }
        Ok(key)
    }

    fn opening_key(&mut self) -> Result<Key, Failure> {
        let key = self.existing_key()?.ok_or(VaultError::NotFound)?;
        self.key = Some(key.clone());
        Ok(key)
    }

    fn try_unlock(&mut self, passphrase: &Secret) -> Result<(), Failure> {
        let protection = Protection::read(&self.connection)?;
        if protection.has_passphrase() {
            let key = protection
                .open(passphrase.reveal())
                .ok_or(VaultError::WrongPassphrase)?;
            self.key = Some(key);
            return Ok(());
        }
        self.existing_key().map(|_| ())
    }

    fn try_set_passphrase(&mut self, passphrase: &Secret) -> Result<(), Failure> {
        if passphrase.reveal().chars().count() < SHORTEST_PASSPHRASE {
            return Err(VaultError::WeakPassphrase.into());
        }
        let key = match self.existing_key() {
            Ok(Some(key)) => key,
            Ok(None) => Key::random()?,
            Err(Failure::Vault(VaultError::NoKeychain)) if self.is_empty()? => Key::random()?,
            Err(failure) => return Err(failure),
        };
        protection::protect_with_passphrase(&self.connection, &key, passphrase.reveal())?;
        self.key = Some(key);
        self.forget_keychain_entry()
    }

    fn forget_keychain_entry(&self) -> Result<(), Failure> {
        let vault = Protection::read(&self.connection)?.vault;
        if let Err(error) = self.key_store.delete(&vault) {
            tracing::warn!(%error, "a key may remain in the keychain");
        }
        Ok(())
    }

    fn try_store(&mut self, new: &NewCredential) -> Result<CredentialId, Failure> {
        let context = context(new.profile, &new.origin, &new.username);
        let sealed = self
            .working_key()?
            .seal(new.password.reveal().as_bytes(), &context)?;
        let id: i64 = self.connection.query_row(
            "INSERT INTO credentials (profile, origin, username, sealed_password, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5)
             ON CONFLICT (profile, origin, username) DO UPDATE
             SET sealed_password = excluded.sealed_password, updated_at = excluded.updated_at
             RETURNING id",
            params![
                sql_id(new.profile),
                new.origin,
                new.username,
                sealed,
                new.at.0
            ],
            |row| row.get(0),
        )?;
        Ok(CredentialId(id.cast_unsigned()))
    }

    fn try_reveal(&mut self, id: CredentialId) -> Result<(CredentialSummary, Secret), Failure> {
        let (summary, sealed): (CredentialSummary, Vec<u8>) = self
            .connection
            .query_row(
                &format!("SELECT {COLUMNS}, sealed_password FROM credentials WHERE id = ?1"),
                [id.0.cast_signed()],
                |row| Ok((summary(row)?, row.get(5)?)),
            )
            .optional()?
            .ok_or(VaultError::NotFound)?;
        let context = context(summary.profile, &summary.origin, &summary.username);
        let password = self
            .opening_key()?
            .open(&sealed, &context)
            .ok_or(VaultError::Tampered)?;
        let password = std::str::from_utf8(&password).map_err(|_| VaultError::Tampered)?;
        let password = Secret::new(password);
        Ok((summary, password))
    }

    fn try_reset(&mut self) -> Result<(), Failure> {
        self.forget_keychain_entry()?;
        self.key = None;
        let transaction = self.connection.transaction()?;
        transaction.execute("DELETE FROM credentials", [])?;
        protection::reset(&transaction)?;
        transaction.commit()?;
        Ok(())
    }

    /// Sites, names and sealed passwords leave the journal too. The change itself is done: failing
    /// here does not undo it.
    fn scrub(&self) {
        if let Err(error) = database::scrub_journal(&self.connection) {
            tracing::warn!(%error, "the journal of the passwords was not emptied");
        }
    }

    fn execute(&self, query: &str, id: i64) -> Result<usize, VaultError> {
        let deleted = self.connection.execute(query, [id]);
        self.scrub();
        deleted.map_err(|error| self.describe(error.into()))
    }
}

impl PasswordVault for Vault {
    fn state(&mut self) -> VaultState {
        let refused = match self.existing_key() {
            Ok(key) => {
                self.key = key;
                return VaultState::Ready;
            }
            Err(failure) => self.describe(failure),
        };
        match refused {
            VaultError::KeyLost => VaultState::KeyLost,
            VaultError::NoKeychain => VaultState::NoKeychain,
            VaultError::Storage(error) => VaultState::Unreadable(error),
            _ => VaultState::Locked,
        }
    }

    fn unlock(&mut self, passphrase: &Secret) -> Result<(), VaultError> {
        self.try_unlock(passphrase).map_err(|f| self.describe(f))
    }

    fn lock(&mut self) {
        self.key = None;
    }

    fn set_passphrase(&mut self, passphrase: &Secret) -> Result<(), VaultError> {
        let set = self.try_set_passphrase(passphrase);
        // The key sealed with the former passphrase is there.
        self.scrub();
        set.map_err(|f| self.describe(f))
    }

    fn store(&mut self, credential: &NewCredential) -> Result<CredentialId, VaultError> {
        let stored = self.try_store(credential);
        self.scrub();
        stored.map_err(|f| self.describe(f))
    }

    fn list(&self, profile: ProfileId) -> Result<Vec<CredentialSummary>, VaultError> {
        let query = format!(
            "SELECT {COLUMNS} FROM credentials WHERE profile = ?1 ORDER BY origin, username"
        );
        self.connection
            .prepare_cached(&query)
            .and_then(|mut statement| statement.query_map([sql_id(profile)], summary)?.collect())
            .map_err(|error| self.describe(error.into()))
    }

    fn reveal(&mut self, id: CredentialId) -> Result<(CredentialSummary, Secret), VaultError> {
        self.try_reveal(id).map_err(|f| self.describe(f))
    }

    fn delete(&mut self, id: CredentialId) -> Result<(), VaultError> {
        match self.execute("DELETE FROM credentials WHERE id = ?1", id.0.cast_signed())? {
            0 => Err(VaultError::NotFound),
            _ => Ok(()),
        }
    }

    fn delete_profile(&mut self, profile: ProfileId) -> Result<(), VaultError> {
        self.execute(
            "DELETE FROM credentials WHERE profile = ?1",
            sql_id(profile),
        )
        .map(|_| ())
    }

    fn reset(&mut self) -> Result<(), VaultError> {
        let reset = self.try_reset();
        self.scrub();
        reset.map_err(|f| self.describe(f))
    }
}

/// The user only learns that the keychain does not answer: the reason goes to the log.
fn no_keychain(error: &KeyStoreError) -> VaultError {
    tracing::warn!(%error, "the keychain does not answer");
    VaultError::NoKeychain
}

/// Read by [`summary`].
const COLUMNS: &str = "id, profile, origin, username, updated_at";

fn summary(row: &Row<'_>) -> rusqlite::Result<CredentialSummary> {
    Ok(CredentialSummary {
        id: CredentialId(row.get::<_, i64>(0)?.cast_unsigned()),
        profile: ProfileId(row.get::<_, i64>(1)?.cast_unsigned()),
        origin: row.get(2)?,
        username: row.get(3)?,
        updated_at: Timestamp(row.get(4)?),
    })
}

const fn sql_id(profile: ProfileId) -> i64 {
    profile.0.cast_signed()
}

/// What a password belongs to, without ambiguity between neighbouring fields.
fn context(profile: ProfileId, origin: &str, username: &str) -> Vec<u8> {
    let mut context = b"solstice/password/1".to_vec();
    context.extend(profile.0.to_le_bytes());
    for field in [origin, username] {
        context.extend((field.len() as u64).to_le_bytes());
        context.extend(field.as_bytes());
    }
    context
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    proptest! {
        #[test]
        fn different_owners_have_different_contexts(
            one: (u64, String, String), other: (u64, String, String)
        ) {
            let same = context(ProfileId(one.0), &one.1, &one.2)
                == context(ProfileId(other.0), &other.1, &other.2);
            prop_assert_eq!(same, one == other);
        }
    }

    #[test]
    fn characters_cannot_slide_from_the_origin_to_the_username() {
        assert_ne!(
            context(ProfileId(1), "https://a.test", "bob"),
            context(ProfileId(1), "https://a.testb", "ob")
        );
    }
}
