//! Strongly typed identifiers: a [`SpaceId`] can never be used where a [`TabId`] is expected.

use serde::{Deserialize, Serialize};
use std::fmt;

macro_rules! ids {
    ($($(#[$doc:meta])* $name:ident),+ $(,)?) => {$(
        $(#[$doc])*
        #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        #[serde(transparent)]
        pub struct $name(pub u64);

        impl fmt::Debug for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, concat!(stringify!($name), "#{}"), self.0)
            }
        }

        impl From<u64> for $name {
            fn from(raw: u64) -> Self {
                Self(raw)
            }
        }
    )+};
}

ids! {
    ProfileId,
    SpaceId,
    /// Identifies a tab, and the live page that shows it. The two share one identity so that a
    /// preview can become a tab without reloading.
    TabId,
    FolderId,
    SplitId,
    WindowId,
    DownloadId,
    TweakId,
    RuleId,
    PromptId,
    ToastId,
    BoardId,
    NoteId,
    CredentialId,
}

/// Anything that occupies a row in the sidebar.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ItemId {
    Tab(TabId),
    Folder(FolderId),
    Split(SplitId),
}

impl From<TabId> for ItemId {
    fn from(id: TabId) -> Self {
        Self::Tab(id)
    }
}

impl From<FolderId> for ItemId {
    fn from(id: FolderId) -> Self {
        Self::Folder(id)
    }
}

impl From<SplitId> for ItemId {
    fn from(id: SplitId) -> Self {
        Self::Split(id)
    }
}

/// Hands out identifiers that are unique for the lifetime of the user's data.
///
/// A persisted counter rather than randomness: runs are reproducible and ids are never reused.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct IdSequence(u64);

impl Default for IdSequence {
    fn default() -> Self {
        Self(1)
    }
}

impl IdSequence {
    pub fn allocate<T: From<u64>>(&mut self) -> T {
        let raw = self.0;
        self.0 += 1;
        T::from(raw)
    }

    /// Guarantees that every id handed out from now on is greater than `raw`.
    pub fn skip_past(&mut self, raw: u64) {
        self.0 = self.0.max(raw.saturating_add(1));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sequence_never_repeats_an_id() {
        let mut ids = IdSequence::default();
        let first: TabId = ids.allocate();
        let second: TabId = ids.allocate();
        assert_ne!(first, second);
    }

    #[test]
    fn skipping_past_an_id_already_behind_changes_nothing() {
        let mut ids = IdSequence::default();
        ids.skip_past(40);
        ids.skip_past(3);
        assert_eq!(ids.allocate::<TabId>(), TabId(41));
    }
}
