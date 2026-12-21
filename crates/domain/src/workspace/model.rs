use crate::ids::{FolderId, ItemId, ProfileId, SpaceId, SplitId, TabId};
use crate::theme::SpaceTheme;
use crate::time::Timestamp;
use serde::{Deserialize, Serialize};

pub const MAX_PANES: usize = 4;
pub const MAX_FAVORITES: usize = 12;
pub const MAX_ARCHIVE: usize = 2_000;

/// How long an idle tab may stay in the "today" list before it is archived.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ArchiveAfter {
    #[default]
    TwelveHours,
    OneDay,
    SevenDays,
    ThirtyDays,
    Never,
}

/// An identity: its own cookies, storage, passwords and favourites.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Profile {
    pub id: ProfileId,
    pub name: String,
    /// Shared by every space that uses the profile.
    pub favorites: Vec<TabId>,
    pub archive_after: ArchiveAfter,
}

/// A themed context holding its own pinned and temporary tabs.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Space {
    pub id: SpaceId,
    pub name: String,
    /// An emoji, or the name of a glyph from the built-in set.
    pub icon: String,
    pub theme: SpaceTheme,
    pub profile: ProfileId,
    pub pinned: Vec<ItemId>,
    pub today: Vec<ItemId>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Tab {
    pub id: TabId,
    pub url: String,
    pub title: String,
    /// Name chosen by the user; wins over the page title.
    pub custom_title: Option<String>,
    pub favicon: Option<String>,
    /// For pinned tabs and favourites: the address the tab returns to when it is reset.
    pub home_url: Option<String>,
    pub created_at: Timestamp,
    pub last_active_at: Timestamp,
}

/// Keeps a folder in step with an external list (RSS or Atom).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct FeedSource {
    pub url: String,
    pub refresh_minutes: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Folder {
    pub id: FolderId,
    pub name: String,
    pub icon: Option<String>,
    pub collapsed: bool,
    pub children: Vec<ItemId>,
    pub feed: Option<FeedSource>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SplitAxis {
    #[default]
    Row,
    Column,
}

/// Two to [`MAX_PANES`] tabs shown side by side and activated as one.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Split {
    pub id: SplitId,
    pub axis: SplitAxis,
    pub panes: Vec<TabId>,
    /// Share of the axis taken by each pane; same length as `panes`, sums to 1.
    pub ratios: Vec<f32>,
    pub custom_title: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ArchiveReason {
    Expired,
    Closed,
    Cleared,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ArchivedTab {
    pub tab: Tab,
    pub space: SpaceId,
    pub archived_at: Timestamp,
    pub reason: ArchiveReason,
}

/// Where an item lives, or should go. Indices count positions before the move takes place.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Destination {
    Favorites { profile: ProfileId, index: usize },
    Pinned { space: SpaceId, index: usize },
    Folder { folder: FolderId, index: usize },
    Today { space: SpaceId, index: usize },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SplitSide {
    Left,
    Right,
    Top,
    Bottom,
}
