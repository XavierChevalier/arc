//! Answers to what a feature asked, once the reason of the ask was found again.

use crate::ports::engine::Secret;
use crate::ports::storage::{HistoryPage, RandomBytes};
use crate::ports::system::{FetchError, Fetched};
use solstice_domain::credentials::CredentialSummary;
use solstice_domain::geometry::Size;
use solstice_domain::importing::ImportedData;
use solstice_domain::library::HistoryEntry;
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Reply {
    /// Empty when the user cancelled.
    Files(Vec<PathBuf>),
    Fetched(Result<Fetched, FetchError>),
    History(HistoryPage),
    Suggested(Vec<HistoryEntry>),
    Password {
        credential: CredentialSummary,
        password: Secret,
    },
    SamePassword(bool),
    RandomBytes(RandomBytes),
    /// What is in a directory.
    Names(Vec<String>),
    Asset {
        name: String,
        size: Size,
    },
    Read(Vec<u8>),
    /// What another browser had.
    Imported(ImportedData),
    Written(PathBuf),
    Refused(String),
    Pasted(Option<String>),
    /// The clipboard holds something else.
    NoPicture,
    NotificationClicked,
}
