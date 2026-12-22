//! A small, typical set of candidates for the tests of the command bar.

use super::{
    ActionCandidate, ArchivedCandidate, Candidates, CommandBarMode, OmniboxRequest, SpaceCandidate,
    Suggestion, TabCandidate, suggest,
};
use crate::ids::{ProfileId, SpaceId, TabId};
use crate::library::HistoryEntry;
use crate::settings::{SearchEngine, Settings};
use crate::time::{DAY, HOUR, Timestamp};

const NOW: Timestamp = Timestamp(1_000 * DAY);

/// Everything a user has, owned by the test.
pub(super) struct World {
    pub(super) tabs: Vec<TabCandidate<'static>>,
    pub(super) spaces: Vec<SpaceCandidate<'static>>,
    pub(super) archived: Vec<ArchivedCandidate<'static>>,
    pub(super) history: Vec<HistoryEntry>,
    pub(super) actions: Vec<ActionCandidate<'static>>,
    pub(super) engines: Vec<SearchEngine>,
    pub(super) remote: Vec<String>,
}

impl World {
    pub(super) fn empty() -> Self {
        Self {
            tabs: Vec::new(),
            spaces: Vec::new(),
            archived: Vec::new(),
            history: Vec::new(),
            actions: Vec::new(),
            engines: Settings::default().search_engines,
            remote: Vec::new(),
        }
    }

    pub(super) fn typical() -> Self {
        Self {
            tabs: vec![
                tab(1, "Rust by Example", "https://doc.example.org/rust/", 3),
                tab(2, "Weather in Lyon", "https://weather.example/lyon", 1),
            ],
            spaces: vec![SpaceCandidate {
                space: SpaceId(1),
                name: "Rust work",
                icon: "🦀",
            }],
            archived: vec![ArchivedCandidate {
                tab: TabId(90),
                title: "Rust release notes",
                url: "https://blog.example.org/rust-notes",
                favicon: None,
                archived_at: NOW,
            }],
            history: vec![
                visit("Repositories", "https://github.com/", 40, 0),
                visit("rust-lang/rust", "https://github.com/rust-lang/rust", 12, 1),
                visit("Rust by Example", "https://doc.example.org/rust", 9, 1),
                visit("Cooking rusk", "https://food.example/rusk", 1, 200),
            ],
            actions: vec![
                action("new-tab", "New tab", "open page onglet"),
                action("find", "Find in page", "search text"),
                action("settings", "Settings", "preferences rustic"),
            ],
            remote: vec!["rust language".into(), "rust book".into()],
            ..Self::empty()
        }
    }

    pub(super) fn suggest(&self, request: &OmniboxRequest<'_>) -> Vec<Suggestion> {
        let candidates = Candidates {
            tabs: &self.tabs,
            spaces: &self.spaces,
            archived: &self.archived,
            history: &self.history,
            actions: &self.actions,
            engines: &self.engines,
            default_engine: "duckduckgo",
            remote: &self.remote,
            now: NOW,
        };
        suggest(request, &candidates)
    }

    pub(super) fn typed(&self, text: &str) -> Vec<Suggestion> {
        self.suggest(&OmniboxRequest {
            text,
            ..OmniboxRequest::default()
        })
    }

    pub(super) fn in_mode(&self, mode: CommandBarMode, text: &str) -> Vec<Suggestion> {
        self.suggest(&OmniboxRequest {
            text,
            mode,
            ..OmniboxRequest::default()
        })
    }
}

fn tab(id: u64, title: &'static str, url: &'static str, hours_ago: i64) -> TabCandidate<'static> {
    TabCandidate {
        tab: TabId(id),
        space: Some(SpaceId(1)),
        title,
        url,
        favicon: None,
        last_active_at: Timestamp(NOW.0 - hours_ago * HOUR),
    }
}

pub(super) fn visit(title: &str, url: &str, visit_count: u32, days_ago: i64) -> HistoryEntry {
    HistoryEntry {
        id: 0,
        url: url.into(),
        title: title.into(),
        favicon: None,
        profile: ProfileId(1),
        visited_at: Timestamp(NOW.0 - days_ago * DAY),
        visit_count,
    }
}

fn action(
    id: &'static str,
    label: &'static str,
    keywords: &'static str,
) -> ActionCandidate<'static> {
    ActionCandidate {
        id,
        label,
        keywords,
        shortcut: "",
    }
}
