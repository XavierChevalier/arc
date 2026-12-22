//! Persistence adapters: workspace files, history database, secrets.
//!
//! One process owns the data at a time ([`InstanceLock`]). Whatever is slow runs on a thread of
//! its own ([`Background`]), so that the interface never waits for the disk.

mod assets;
mod background;
mod database;
mod directories;
mod documents;
mod file_cache;
mod history;
mod instance_lock;
mod listing;
mod other_browsers;
mod private_files;
mod random;
mod vault;

pub use assets::FileAssets;
pub use background::Background;
pub use directories::Directories;
pub use documents::{JsonDocuments, Migration, Migrations};
pub use file_cache::DiskCache;
pub use history::SqliteHistory;
pub use instance_lock::InstanceLock;
pub use listing::names_in;
pub use other_browsers::{forget_other_browsers, read_other_browser};
pub use random::random_bytes;
pub use vault::{Key, KeyStore, KeyStoreError, MemoryKeyStore, SystemKeychain, Vault};
