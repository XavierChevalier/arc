//! What the command bar proposes for what the user typed.
//!
//! [`suggest`] is a pure function: the caller hands over everything that may be proposed and the
//! current time, and gets rows back, best first. The first row is always what Enter does.

mod calculator;
mod candidates;
mod completion;
mod dedupe;
mod discretion;
mod fold;
mod frecency;
mod keyword;
mod matches;
mod matching;
mod primary;
mod rows;
mod suggest;
#[cfg(test)]
mod test_world;
mod word;

pub use candidates::{
    ActionCandidate, ArchivedCandidate, Candidates, OmniboxRequest, SpaceCandidate, TabCandidate,
};
pub use frecency::frecency;
pub use keyword::{KeywordMatch, engine_for_keyword};
pub use matching::{TextMatch, match_text};
pub use primary::{RemoteQuery, remote_query};
pub use suggest::suggest;

use crate::ids::{SpaceId, TabId};
use std::ops::Range;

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
    /// The typed text is an arithmetic expression; choosing the row copies the result.
    Calculation {
        result: String,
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
    /// Byte ranges of `title` that match what was typed, sorted and disjoint.
    pub title_matches: Vec<Range<usize>>,
    /// Same for `subtitle`.
    pub subtitle_matches: Vec<Range<usize>>,
    /// What to show, selected, after the typed text. Only the first row may have one.
    pub completion: Option<String>,
}

impl Suggestion {
    /// A row with a title and nothing else.
    pub fn new(target: SuggestionTarget, title: impl Into<String>) -> Self {
        Self {
            target,
            title: title.into(),
            subtitle: String::new(),
            icon: None,
            score: 0.0,
            title_matches: Vec::new(),
            subtitle_matches: Vec::new(),
            completion: None,
        }
    }
}
