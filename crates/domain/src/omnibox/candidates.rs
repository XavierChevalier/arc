//! What the engine works on: the text, and everything that could be proposed for it.

use super::CommandBarMode;
use crate::ids::{SpaceId, TabId};
use crate::library::HistoryEntry;
use crate::settings::SearchEngine;
use crate::time::Timestamp;

/// What the user typed, and how to take it.
#[derive(Clone, Copy, Debug)]
pub struct OmniboxRequest<'a> {
    pub text: &'a str,
    pub mode: CommandBarMode,
    /// Id of the engine picked with Tab: the whole text is then a query for it.
    pub engine: Option<&'a str>,
    /// Turn off just after a deletion, or the text would grow back under the cursor.
    pub complete_inline: bool,
    pub https_first: bool,
    /// The home directory, to understand `~/notes.html`.
    pub home: Option<&'a str>,
    /// Most rows wanted.
    pub limit: usize,
}

impl Default for OmniboxRequest<'_> {
    fn default() -> Self {
        Self {
            text: "",
            mode: CommandBarMode::default(),
            engine: None,
            complete_inline: true,
            https_first: true,
            home: None,
            limit: 8,
        }
    }
}

/// Everything that may be proposed. Lists are borrowed: they are read at each keystroke.
#[derive(Clone, Copy, Debug, Default)]
pub struct Candidates<'a> {
    /// Open tabs, except the one on screen.
    pub tabs: &'a [TabCandidate<'a>],
    pub spaces: &'a [SpaceCandidate<'a>],
    pub archived: &'a [ArchivedCandidate<'a>],
    /// In any order. The time to answer grows with this list: the few thousand pages visited
    /// last are enough.
    pub history: &'a [HistoryEntry],
    /// The actions possible now, the most useful first: that is the order when nothing is typed.
    pub actions: &'a [ActionCandidate<'a>],
    pub engines: &'a [SearchEngine],
    /// Id of the engine to use when none is named.
    pub default_engine: &'a str,
    /// Completions received from the engine for the current text, best first.
    pub remote: &'a [String],
    pub now: Timestamp,
}

#[derive(Clone, Copy, Debug)]
pub struct TabCandidate<'a> {
    pub tab: TabId,
    pub space: Option<SpaceId>,
    /// As shown in the sidebar.
    pub title: &'a str,
    pub url: &'a str,
    pub favicon: Option<&'a str>,
    pub last_active_at: Timestamp,
}

#[derive(Clone, Copy, Debug)]
pub struct SpaceCandidate<'a> {
    pub space: SpaceId,
    pub name: &'a str,
    pub icon: &'a str,
}

#[derive(Clone, Copy, Debug)]
pub struct ArchivedCandidate<'a> {
    pub tab: TabId,
    pub title: &'a str,
    pub url: &'a str,
    pub favicon: Option<&'a str>,
    pub archived_at: Timestamp,
}

#[derive(Clone, Copy, Debug)]
pub struct ActionCandidate<'a> {
    pub id: &'static str,
    /// In the language of the interface.
    pub label: &'a str,
    /// Other words that find the action.
    pub keywords: &'a str,
    /// Shown at the end of the row; may be empty.
    pub shortcut: &'a str,
}

impl<'a> Candidates<'a> {
    /// The chosen engine, or the first one when it was removed.
    pub(super) fn default_engine(&self) -> Option<&'a SearchEngine> {
        self.engine(self.default_engine).or(self.engines.first())
    }

    pub(super) fn engine(&self, id: &str) -> Option<&'a SearchEngine> {
        self.engines.iter().find(|engine| engine.id == id)
    }
}
