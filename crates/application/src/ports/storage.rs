//! Durable data: documents, history, icons, passwords, board images.
//!
//! Every method may touch the disk. [`Documents`] answers at once and writes in the background;
//! the other traits are synchronous and `Send`, so the runtime gives each one its own thread.

use crate::ports::engine::Secret;
use serde::Serialize;
use serde::de::DeserializeOwned;
use solstice_domain::credentials::CredentialSummary;
use solstice_domain::ids::{BoardId, CredentialId, ProfileId};
use solstice_domain::importing::ImportedVisit;
use solstice_domain::library::HistoryEntry;
use solstice_domain::time::Timestamp;
use std::collections::BTreeSet;

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum StorageError {
    /// Neither the document nor its backup can be read. The damaged file is kept aside.
    #[error("“{0}” is damaged and has no usable backup")]
    Damaged(String),
    /// The file comes from a later version of the application. It is kept aside.
    #[error("“{0}” was written by a newer version")]
    TooRecent(String),
    #[error("not allowed to access “{0}”")]
    AccessDenied(String),
    #[error("the disk is full")]
    DiskFull,
    #[error("{0}")]
    Failed(String),
}

/// A piece of state saved as a whole.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DocumentKey {
    Workspace,
    Settings,
    Tweaks,
    RoutingRules,
    Permissions,
    /// Sites where the user does not want passwords to be saved.
    NeverSavePasswords,
    /// How large each site is shown.
    Zooms,
    Downloads,
    /// The windows and what each one shows.
    Session,
    Board(BoardId),
}

/// A document read back from disk.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Loaded<T> {
    pub value: T,
    /// The last version was damaged and this is the one before: the user deserves to know.
    pub recovered: bool,
}

/// A save that did not reach the disk. The previous version is still there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SaveFailure {
    pub key: DocumentKey,
    pub error: StorageError,
}

/// Whole values written atomically, any `serde` type.
pub trait Documents {
    /// `None` when the document was never saved.
    fn load<T: DeserializeOwned>(
        &self,
        key: DocumentKey,
    ) -> Result<Option<Loaded<T>>, StorageError>;

    /// Queues the value and returns at once. When a document is saved again before the first
    /// write started, only the last value is written.
    fn save<T: Serialize + Send + 'static>(&self, key: DocumentKey, value: T);

    /// Queued like a save, and forgets the backup too.
    fn delete(&self, key: DocumentKey);

    /// Queued like a save: what the last changes erased from a document must not remain in its
    /// backup.
    fn forget_previous(&self, key: DocumentKey);

    /// The documents that exist, in order. Lets boards be listed.
    fn keys(&self) -> Result<Vec<DocumentKey>, StorageError>;

    /// Waits until everything queued is on disk; returns the failures since the last call.
    fn flush(&self) -> Vec<SaveFailure>;
}

/// A page the user reached.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Visit {
    pub profile: ProfileId,
    pub url: String,
    pub title: String,
    pub at: Timestamp,
}

/// What the page told about itself after the visit was recorded. `None` leaves things as is.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PageDetails {
    pub title: Option<String>,
    pub favicon: Option<String>,
}

/// Marks the end of a page of results; opaque to callers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct HistoryCursor {
    pub visited_at: Timestamp,
    pub id: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HistoryQuery {
    pub profile: ProfileId,
    /// Words to find in titles and addresses, in any order, ignoring case and accents. The last
    /// letters may be missing. Empty matches everything.
    pub text: String,
    pub limit: usize,
    /// Continue after a previous page of results.
    pub after: Option<HistoryCursor>,
}

/// Most recently visited first.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HistoryPage {
    pub entries: Vec<HistoryEntry>,
    /// `None` on the last page.
    pub next: Option<HistoryCursor>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HistoryDeletion {
    /// One address and all its visits.
    Entry(i64),
    /// The visits from `from` (included) to `until` (excluded). An address also visited outside
    /// the range stays, with a lower count.
    Range {
        from: Timestamp,
        until: Timestamp,
    },
    /// A host and its sub-domains.
    Host(String),
    Everything,
}

pub trait History: Send {
    /// The same address again within a few minutes is the same visit: only its date moves.
    fn record(&mut self, visit: &Visit) -> Result<(), StorageError>;

    /// Completes a recorded page. Unknown addresses are ignored.
    fn describe(
        &mut self,
        profile: ProfileId,
        url: &str,
        details: &PageDetails,
    ) -> Result<(), StorageError>;

    fn import(&mut self, profile: ProfileId, visits: &[ImportedVisit]) -> Result<(), StorageError>;

    /// The history page: chronological, everything can be reached.
    fn search(&self, query: &HistoryQuery) -> Result<HistoryPage, StorageError>;

    /// The command bar: the best matches first, by frequency and recency. Cheap at any size.
    fn suggest(
        &self,
        profile: ProfileId,
        text: &str,
        limit: usize,
    ) -> Result<Vec<HistoryEntry>, StorageError>;

    fn delete(&mut self, profile: ProfileId, what: &HistoryDeletion) -> Result<(), StorageError>;
}

/// Icons of sites, by address.
pub trait FaviconCache: Send {
    /// `None` when unknown or expired.
    fn favicon(&self, url: &str, now: Timestamp) -> Result<Option<Vec<u8>>, StorageError>;

    fn store_favicon(
        &mut self,
        url: &str,
        bytes: &[u8],
        expires_at: Timestamp,
    ) -> Result<(), StorageError>;

    fn remove_expired_favicons(&mut self, now: Timestamp) -> Result<(), StorageError>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VaultState {
    Ready,
    /// Protected by a passphrase that was not given yet.
    Locked,
    /// The system keychain does not answer. Passwords are refused; while the vault is empty, a
    /// passphrase can be used instead.
    NoKeychain,
    /// Passwords exist but the key that opens them is gone. Only a reset helps.
    KeyLost,
    /// The file cannot be read: nobody knows what it holds, nor what protects it.
    Unreadable(StorageError),
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum VaultError {
    #[error("the vault is locked")]
    Locked,
    #[error("no system keychain is available, and no passphrase is set")]
    NoKeychain,
    #[error("the passphrase is wrong")]
    WrongPassphrase,
    #[error("the passphrase is too short")]
    WeakPassphrase,
    #[error("the key of the vault is gone")]
    KeyLost,
    #[error("this password was altered and cannot be read")]
    Tampered,
    #[error("no such password")]
    NotFound,
    #[error(transparent)]
    Storage(#[from] StorageError),
}

/// A password to keep. The clear text exists only here and in the page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewCredential {
    pub profile: ProfileId,
    /// `scheme://host[:port]`
    pub origin: String,
    pub username: String,
    pub password: Secret,
    pub at: Timestamp,
}

/// Drawn by the system to make a password of: as secret as the password itself.
#[derive(Clone, PartialEq, Eq)]
pub struct RandomBytes(Vec<u8>);

impl RandomBytes {
    pub const fn new(bytes: Vec<u8>) -> Self {
        Self(bytes)
    }

    pub fn as_slice(&self) -> &[u8] {
        &self.0
    }
}

impl std::fmt::Debug for RandomBytes {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("RandomBytes(…)")
    }
}

/// Saved passwords, encrypted at rest.
pub trait PasswordVault: Send {
    fn state(&mut self) -> VaultState;

    /// Opens a vault protected by a passphrase.
    fn unlock(&mut self, passphrase: &Secret) -> Result<(), VaultError>;

    /// Forgets the key until the next [`Self::unlock`]. No effect with a system keychain.
    fn lock(&mut self);

    /// Protects the vault with a passphrase instead of the system keychain. The vault must be
    /// ready or empty.
    fn set_passphrase(&mut self, passphrase: &Secret) -> Result<(), VaultError>;

    /// Replaces the password of the same profile, origin and username, if any.
    fn store(&mut self, credential: &NewCredential) -> Result<CredentialId, VaultError>;

    fn list(&self, profile: ProfileId) -> Result<Vec<CredentialSummary>, VaultError>;

    fn reveal(&mut self, id: CredentialId) -> Result<(CredentialSummary, Secret), VaultError>;

    fn delete(&mut self, id: CredentialId) -> Result<(), VaultError>;

    fn delete_profile(&mut self, profile: ProfileId) -> Result<(), VaultError>;

    /// Erases every password and the key.
    fn reset(&mut self) -> Result<(), VaultError>;
}

/// Images of boards. The name of an asset derives from its content.
pub trait Assets: Send {
    /// Returns the name to put in the board. Storing the same image twice keeps one copy.
    fn store(&self, bytes: &[u8]) -> Result<String, StorageError>;

    fn load(&self, name: &str) -> Result<Option<Vec<u8>>, StorageError>;

    /// Deletes every asset that no board uses any more.
    fn keep_only(&self, used: &BTreeSet<String>) -> Result<(), StorageError>;
}

/// Files that can be downloaded again, such as filter lists. The system may delete them.
pub trait FileCache: Send {
    fn read(&self, name: &str) -> Result<Option<CachedFile>, StorageError>;

    fn write(&self, name: &str, bytes: &[u8], at: Timestamp) -> Result<(), StorageError>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CachedFile {
    pub bytes: Vec<u8>,
    pub stored_at: Timestamp,
}
