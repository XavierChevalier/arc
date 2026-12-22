use crate::ids::{FolderId, ItemId, ProfileId, SpaceId, SplitId, TabId};
use crate::theme::SpaceTheme;
use crate::time::{DAY, HOUR, Timestamp};
use serde::{Deserialize, Serialize};

pub const MAX_PANES: usize = 4;
pub const MAX_FAVORITES: usize = 12;
pub const MAX_ARCHIVE: usize = 2_000;
/// Folders inside folders: a folder at the top of the pinned list is at level 1.
pub const MAX_FOLDER_DEPTH: usize = 5;
/// Below this share of the axis, a pane is too thin to be read or grabbed.
pub const MIN_PANE_RATIO: f32 = 0.15;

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

impl ArchiveAfter {
    /// Milliseconds a tab may stay idle; `None` when tabs are kept for ever.
    pub const fn idle_limit(self) -> Option<i64> {
        match self {
            Self::TwelveHours => Some(12 * HOUR),
            Self::OneDay => Some(DAY),
            Self::SevenDays => Some(7 * DAY),
            Self::ThirtyDays => Some(30 * DAY),
            Self::Never => None,
        }
    }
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

impl Tab {
    /// A tab nobody has looked at yet, untitled until its page reports a title.
    pub fn new(id: TabId, url: impl Into<String>, now: Timestamp) -> Self {
        Self {
            id,
            url: url.into(),
            title: String::new(),
            custom_title: None,
            favicon: None,
            home_url: None,
            created_at: now,
            last_active_at: now,
        }
    }

    /// The name chosen by the user, else the title of the page, else its address.
    pub fn display_title(&self) -> &str {
        let is_written = |title: &&str| !title.trim().is_empty();
        let name = self.custom_title.as_deref().filter(is_written);
        name.or_else(|| Some(self.title.as_str()).filter(is_written))
            .unwrap_or(&self.url)
    }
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
    /// Left idle for too long.
    Expired,
    /// Closed by the user, alone or among others.
    Closed,
    /// Swept away with the rest of a day, a space or a profile.
    Cleared,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ArchivedTab {
    pub tab: Tab,
    /// The space it came from, which may have been deleted since.
    pub space: SpaceId,
    pub archived_at: Timestamp,
    pub reason: ArchiveReason,
}

/// Where an item should go. Indices count positions before the move takes place; an index past the
/// end means "at the end".
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Destination {
    Favorites { profile: ProfileId, index: usize },
    Pinned { space: SpaceId, index: usize },
    Folder { folder: FolderId, index: usize },
    Today { space: SpaceId, index: usize },
}

/// The edge of a tab on which another one is dropped to be shown next to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SplitSide {
    Left,
    Right,
    Top,
    Bottom,
}

impl SplitSide {
    pub const fn axis(self) -> SplitAxis {
        match self {
            Self::Left | Self::Right => SplitAxis::Row,
            Self::Top | Self::Bottom => SplitAxis::Column,
        }
    }

    /// The dropped tab comes before the other one.
    pub const fn is_leading(self) -> bool {
        matches!(self, Self::Left | Self::Top)
    }
}
