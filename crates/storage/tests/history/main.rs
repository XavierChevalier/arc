//! What the history remembers, finds and forgets.
#![allow(clippy::unwrap_used, reason = "a helper that fails fails its test")]

mod favicons;
mod forgetting;
mod recording;
mod searching;

use proptest::prelude::*;
use solstice_application::ports::storage::{
    FaviconCache, History, HistoryDeletion, HistoryQuery, PageDetails, Visit,
};
use solstice_domain::ids::ProfileId;
use solstice_domain::importing::ImportedVisit;
use solstice_domain::library::HistoryEntry;
use solstice_domain::time::{DAY, HOUR, MINUTE, Timestamp};
use solstice_storage::SqliteHistory;
use std::fs;

const ADA: ProfileId = ProfileId(1);
const BOB: ProfileId = ProfileId(2);
const NOW: Timestamp = Timestamp(1_800_000_000_000);

fn history() -> SqliteHistory {
    SqliteHistory::in_memory().unwrap()
}

fn visit(history: &mut SqliteHistory, url: &str, title: &str, at: Timestamp) {
    history
        .record(&Visit {
            profile: ADA,
            url: url.into(),
            title: title.into(),
            at,
        })
        .unwrap();
}

fn query(text: &str) -> HistoryQuery {
    HistoryQuery {
        profile: ADA,
        text: text.into(),
        limit: 50,
        after: None,
    }
}

fn search(history: &SqliteHistory, text: &str) -> Vec<HistoryEntry> {
    history.search(&query(text)).unwrap().entries
}

fn urls(entries: &[HistoryEntry]) -> Vec<&str> {
    entries.iter().map(|entry| entry.url.as_str()).collect()
}

fn suggested(history: &SqliteHistory, text: &str) -> Vec<String> {
    let entries = history.suggest(ADA, text, 10).unwrap();
    entries.into_iter().map(|entry| entry.url).collect()
}
