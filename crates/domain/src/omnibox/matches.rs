//! Rows for the tabs, pages, spaces and actions that resemble the text.
//!
//! A score is the resemblance (0 to 1) times the weight of the kind, plus a bonus for what is
//! recent or habitual. Weights say which kind wins when two resemble the text equally.

use super::frecency::{frecency, habit, recency};
use super::matching::{FieldsMatch, Query, Scratch, match_text};
use super::primary::{active_engine, search_row};
use super::rows::Row;
use super::{Candidates, CommandBarMode, OmniboxRequest, Suggestion, SuggestionTarget};
use crate::web_address::brief_address;

const TAB: f32 = 115.0;
const SPACE: f32 = 105.0;
const ACTION: f32 = 100.0;
const HISTORY: f32 = 90.0;
const ARCHIVED: f32 = 75.0;

const RECENT_TAB: f32 = 10.0;
const HABITUAL_PAGE: f32 = 30.0;
const RECENT_ARCHIVE: f32 = 5.0;

/// Completions of the engine go under good local matches and above weak ones.
const COMPLETION: f32 = 78.0;
const COMPLETION_STEP: f32 = 3.0;

/// A resemblance with the address, or with the hidden words of an action, counts a little less.
const ADDRESS: f32 = 0.9;
const KEYWORDS: f32 = 0.8;

pub(super) fn matching_rows(request: &OmniboxRequest<'_>, candidates: &Candidates<'_>) -> Vec<Row> {
    let mut rows = remote_rows(request, candidates);
    if request
        .engine
        .is_some_and(|id| candidates.engine(id).is_some())
    {
        // The user chose where to look.
        return rows;
    }
    let query = Query::new(request.text);
    rows.extend(tab_rows(&query, candidates));
    rows.extend(history_rows(&query, candidates, request.limit));
    if request.mode == CommandBarMode::NewTab {
        rows.extend(archived_rows(&query, candidates));
        rows.extend(space_rows(&query, candidates));
        rows.extend(action_rows(&query, candidates));
    }
    rows
}

pub(super) fn tab_rows(query: &Query, candidates: &Candidates<'_>) -> Vec<Row> {
    let matching = candidates.tabs.iter().filter_map(|tab| {
        let page = Page::new(tab.title, tab.url, tab.favicon);
        let found = page.matched(query)?;
        let recent = recency(tab.last_active_at, candidates.now);
        let score = found.score.mul_add(TAB, recent * RECENT_TAB);
        let target = SuggestionTarget::Tab {
            tab: tab.tab,
            space: tab.space,
        };
        Some(Row::tab(page.row(target, score, Some(found)), tab.url))
    });
    matching.collect()
}

fn history_rows(query: &Query, candidates: &Candidates<'_>, limit: usize) -> Vec<Row> {
    let mut scratch = Scratch::default();
    let mut found: Vec<_> = candidates
        .history
        .iter()
        .filter_map(|entry| {
            let page = Page::new(&entry.title, &entry.url, entry.favicon.as_deref());
            let resemblance = query.score_fields(&page.fields(), &mut scratch)?;
            let visits = frecency(entry.visit_count, entry.visited_at, candidates.now);
            let score = resemblance.mul_add(HISTORY, habit(visits) * HABITUAL_PAGE);
            Some((score, page))
        })
        .collect();
    found.sort_by(|(a, _), (b, _)| b.total_cmp(a));
    // Rows own their texts: only build those that have a chance, duplicates included.
    found.truncate(limit.saturating_mul(4));
    found
        .into_iter()
        .map(|(score, page)| {
            let url = page.url.to_owned();
            let found = page.matched(query);
            Row::new(page.row(SuggestionTarget::History { url }, score, found))
        })
        .collect()
}

fn archived_rows(query: &Query, candidates: &Candidates<'_>) -> Vec<Row> {
    let matching = candidates.archived.iter().filter_map(|archived| {
        let page = Page::new(archived.title, archived.url, archived.favicon);
        let found = page.matched(query)?;
        let recent = recency(archived.archived_at, candidates.now);
        let score = found.score.mul_add(ARCHIVED, recent * RECENT_ARCHIVE);
        let target = SuggestionTarget::Archived {
            tab: archived.tab,
            url: archived.url.to_owned(),
        };
        Some(Row::new(page.row(target, score, Some(found))))
    });
    matching.collect()
}

pub(super) fn space_rows(query: &Query, candidates: &Candidates<'_>) -> Vec<Row> {
    let matching = candidates.spaces.iter().filter_map(|space| {
        let found = query.match_fields(&[(space.name, 1.0)])?;
        let target = SuggestionTarget::Space { space: space.space };
        Some(Row::new(Suggestion {
            icon: Some(space.icon.to_owned()),
            score: found.score * SPACE,
            title_matches: first_ranges(found),
            ..Suggestion::new(target, space.name)
        }))
    });
    matching.collect()
}

pub(super) fn action_rows(query: &Query, candidates: &Candidates<'_>) -> Vec<Row> {
    let matching = candidates.actions.iter().filter_map(|action| {
        let found = query.match_fields(&[(action.label, 1.0), (action.keywords, KEYWORDS)])?;
        let target = SuggestionTarget::Action { id: action.id };
        Some(Row::new(Suggestion {
            subtitle: action.shortcut.to_owned(),
            score: found.score * ACTION,
            title_matches: first_ranges(found),
            ..Suggestion::new(target, action.label)
        }))
    });
    matching.collect()
}

fn remote_rows(request: &OmniboxRequest<'_>, candidates: &Candidates<'_>) -> Vec<Row> {
    let Some(engine) = active_engine(request, candidates) else {
        return Vec::new();
    };
    candidates
        .remote
        .iter()
        .filter(|text| !text.trim().is_empty())
        .take(request.limit)
        .enumerate()
        .map(|(index, text)| {
            let score = COMPLETION - COMPLETION_STEP * index as f32;
            let mut row = search_row(engine, text.trim(), score);
            row.title_matches =
                match_text(request.text, &row.title).map_or_else(Vec::new, |found| found.ranges);
            Row::new(row)
        })
        .collect()
}

/// What a row about a page shows.
pub(super) struct Page<'a> {
    title: &'a str,
    url: &'a str,
    favicon: Option<&'a str>,
    address: std::borrow::Cow<'a, str>,
}

impl<'a> Page<'a> {
    pub(super) fn new(title: &'a str, url: &'a str, favicon: Option<&'a str>) -> Self {
        Self {
            title: title.trim(),
            url,
            favicon,
            address: brief_address(url),
        }
    }

    fn fields(&self) -> [(&str, f32); 2] {
        [(self.title, 1.0), (&self.address, ADDRESS)]
    }

    fn matched(&self, query: &Query) -> Option<FieldsMatch> {
        query.match_fields(&self.fields())
    }

    pub(super) fn row(
        &self,
        target: SuggestionTarget,
        score: f32,
        found: Option<FieldsMatch>,
    ) -> Suggestion {
        let mut ranges = found
            .map_or_else(Vec::new, |found| found.ranges)
            .into_iter();
        let title_matches = ranges.next().unwrap_or_default();
        let address_matches = ranges.next().unwrap_or_default();
        let mut row = Suggestion {
            icon: self.favicon.map(ToOwned::to_owned),
            score,
            ..Suggestion::new(target, self.title)
        };
        if self.title.is_empty() {
            // An untitled page is named by its address.
            row.title = self.address.clone().into_owned();
            row.title_matches = address_matches;
        } else {
            row.subtitle = self.address.clone().into_owned();
            row.title_matches = title_matches;
            row.subtitle_matches = address_matches;
        }
        row
    }
}

fn first_ranges(found: FieldsMatch) -> Vec<std::ops::Range<usize>> {
    found.ranges.into_iter().next().unwrap_or_default()
}
