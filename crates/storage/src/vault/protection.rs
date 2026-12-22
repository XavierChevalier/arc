//! How the key of a vault is protected: by the keychain, or by a passphrase.

use super::key::{Key, SALT_LENGTH, fill_randomly};
use rusqlite::{Connection, params};

const PROOF: &[u8] = b"solstice vault";
const PROOF_CONTEXT: &[u8] = b"solstice/proof/1";
const KEY_CONTEXT: &[u8] = b"solstice/key/1";

/// The only row of the table of the same name.
pub(super) struct Protection {
    pub(super) vault: String,
    proof: Option<Vec<u8>>,
    passphrase: Option<(Vec<u8>, Vec<u8>)>,
}

impl Protection {
    pub(super) fn read(sql: &Connection) -> rusqlite::Result<Self> {
        sql.query_row(
            "SELECT vault, proof, salt, sealed_key FROM protection",
            [],
            |row| {
                Ok(Self {
                    vault: row.get(0)?,
                    proof: row.get(1)?,
                    passphrase: row.get::<_, Option<_>>(2)?.zip(row.get::<_, Option<_>>(3)?),
                })
            },
        )
    }

    pub(super) const fn has_passphrase(&self) -> bool {
        self.passphrase.is_some()
    }

    /// True for a new vault, which accepts any key.
    pub(super) fn accepts(&self, key: &Key) -> bool {
        self.proof
            .as_ref()
            .is_none_or(|proof| key.open(proof, PROOF_CONTEXT).is_some())
    }

    /// `None` when the passphrase is wrong, or when there is none.
    pub(super) fn open(&self, passphrase: &str) -> Option<Key> {
        let (salt, sealed_key) = self.passphrase.as_ref()?;
        let bytes = Key::from_passphrase(passphrase, salt)
            .ok()?
            .open(sealed_key, KEY_CONTEXT)?;
        Key::from_bytes(&bytes)
    }
}

/// The keychain holds the key.
pub(super) fn trust_keychain(sql: &Connection, key: &Key) -> Result<(), super::Failure> {
    let proof = key.seal(PROOF, PROOF_CONTEXT)?;
    sql.execute(
        "UPDATE protection SET proof = ?1, salt = NULL, sealed_key = NULL",
        [proof],
    )?;
    Ok(())
}

pub(super) fn protect_with_passphrase(
    sql: &Connection,
    key: &Key,
    passphrase: &str,
) -> Result<(), super::Failure> {
    let mut salt = [0; SALT_LENGTH];
    fill_randomly(&mut salt)?;
    let sealed_key = Key::from_passphrase(passphrase, &salt)?.seal(key.as_bytes(), KEY_CONTEXT)?;
    let proof = key.seal(PROOF, PROOF_CONTEXT)?;
    sql.execute(
        "UPDATE protection SET proof = ?1, salt = ?2, sealed_key = ?3",
        params![proof, salt, sealed_key],
    )?;
    Ok(())
}

/// Back to a new vault, with a new name so that a key left in the keychain is never reused.
pub(super) fn reset(sql: &Connection) -> rusqlite::Result<()> {
    sql.execute(
        "UPDATE protection SET vault = lower(hex(randomblob(16))), proof = NULL, salt = NULL,
         sealed_key = NULL",
        [],
    )?;
    Ok(())
}
