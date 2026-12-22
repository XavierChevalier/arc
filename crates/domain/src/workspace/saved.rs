//! The shape of a workspace in a file: plain lists, easy to read back piece by piece.

use super::{ArchivedTab, Folder, Profile, Space, Split, Tab, Workspace};
use crate::ids::FolderId;
use serde::de::IgnoredAny;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::collections::BTreeSet;

/// What was read from a file, not to be trusted before it is repaired.
#[derive(Default, Deserialize)]
#[serde(default)]
pub(super) struct Saved {
    #[serde(deserialize_with = "readable")]
    pub(super) profiles: Vec<Profile>,
    #[serde(deserialize_with = "readable")]
    pub(super) spaces: Vec<Space>,
    #[serde(deserialize_with = "readable")]
    pub(super) tabs: Vec<Tab>,
    #[serde(deserialize_with = "readable")]
    pub(super) folders: Vec<Folder>,
    #[serde(deserialize_with = "readable")]
    pub(super) splits: Vec<Split>,
    #[serde(deserialize_with = "readable")]
    pub(super) archive: Vec<ArchivedTab>,
    #[serde(deserialize_with = "readable")]
    pub(super) delivered: Vec<Delivered>,
}

/// Addresses a live folder received from its feed.
#[derive(Deserialize)]
pub(super) struct Delivered {
    pub(super) folder: FolderId,
    pub(super) urls: BTreeSet<String>,
}

/// Reads the elements of a list that make sense and skips the others: one damaged tab must not
/// cost the user all of them.
fn readable<'de, D, T>(deserializer: D) -> Result<Vec<T>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Element<T> {
        Readable(T),
        Damaged(IgnoredAny),
    }

    let elements = Vec::<Element<T>>::deserialize(deserializer)?;
    Ok(elements
        .into_iter()
        .filter_map(|element| match element {
            Element::Readable(value) => Some(value),
            Element::Damaged(_) => None,
        })
        .collect())
}

impl Serialize for Workspace {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        #[derive(Serialize)]
        struct Borrowed<'a> {
            profiles: &'a [Profile],
            spaces: &'a [Space],
            tabs: Vec<&'a Tab>,
            folders: Vec<&'a Folder>,
            splits: Vec<&'a Split>,
            archive: &'a [ArchivedTab],
            delivered: Vec<BorrowedDelivered<'a>>,
        }

        #[derive(Serialize)]
        struct BorrowedDelivered<'a> {
            folder: FolderId,
            urls: &'a BTreeSet<String>,
        }

        Borrowed {
            profiles: &self.profiles,
            spaces: &self.spaces,
            tabs: self.tabs.values().collect(),
            folders: self.folders.values().collect(),
            splits: self.splits.values().collect(),
            archive: &self.archive,
            delivered: self
                .delivered
                .iter()
                .map(|(folder, urls)| BorrowedDelivered {
                    folder: *folder,
                    urls,
                })
                .collect(),
        }
        .serialize(serializer)
    }
}
