//! Saved passwords, as seen by everything except the vault.

use crate::ids::{CredentialId, ProfileId};
use crate::time::Timestamp;
use serde::{Deserialize, Serialize};

/// A credential without its secret: the only form the interface ever holds.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CredentialSummary {
    pub id: CredentialId,
    pub profile: ProfileId,
    pub origin: String,
    pub username: String,
    pub updated_at: Timestamp,
}
