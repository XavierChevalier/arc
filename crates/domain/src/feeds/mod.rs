//! RSS and Atom feeds behind live folders.

mod discovery;
mod encoding;
mod reader;
#[cfg(test)]
mod tests;
mod text;

pub use discovery::{FeedLink, discover_feeds};

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FeedEntry {
    pub title: String,
    pub url: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Feed {
    pub title: String,
    pub entries: Vec<FeedEntry>,
}

/// Larger documents are refused without being read.
pub const MAX_DOCUMENT_BYTES: usize = 8 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum FeedError {
    #[error("the feed is too large")]
    TooLarge,
    /// Often a web page: [`discover_feeds`] may tell where the feed is.
    #[error("this address does not lead to a feed")]
    NotAFeed,
    #[error("the feed is damaged")]
    Malformed,
}

/// Reads RSS 0.9x, 1.0, 2.0 or Atom. `address` is where the document comes from: its links may
/// be relative to it. Entries keep their order; those that lead nowhere are left out.
pub fn parse_feed(document: &[u8], address: &str) -> Result<Feed, FeedError> {
    if document.len() > MAX_DOCUMENT_BYTES {
        return Err(FeedError::TooLarge);
    }
    reader::read(&encoding::decode(document), address)
}
