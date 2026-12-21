//! What the command bar proposes for what the user typed.

use crate::ids::{SpaceId, TabId};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum CommandBarMode {
    #[default]
    NewTab,
    EditAddress,
    AddSplit,
    Actions,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SuggestionTarget {
    Navigate {
        url: String,
    },
    Search {
        url: String,
        query: String,
        engine: String,
    },
    Tab {
        tab: TabId,
        space: Option<SpaceId>,
    },
    History {
        url: String,
    },
    Archived {
        tab: TabId,
        url: String,
    },
    Space {
        space: SpaceId,
    },
    Action {
        id: &'static str,
    },
}

/// A row of the command bar.
#[derive(Clone, Debug, PartialEq)]
pub struct Suggestion {
    pub target: SuggestionTarget,
    pub title: String,
    pub subtitle: String,
    /// Favicon address, emoji or glyph name.
    pub icon: Option<String>,
    /// Higher is better; only meaningful within one list.
    pub score: f32,
}
