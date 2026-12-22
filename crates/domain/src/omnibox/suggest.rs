//! The entry point: which rows for which mode.

use super::frecency::frecency;
use super::matches::{Page, action_rows, matching_rows, space_rows};
use super::matching::Query;
use super::primary::primary_rows;
use super::rows::{Quota, Row, assemble};
use super::{Candidates, CommandBarMode, OmniboxRequest, Suggestion, SuggestionTarget};

/// The rows to show for what is typed, best first.
///
/// With a text, the first row is what Enter does: go to the address, or search. An address the
/// user goes to often is completed (see [`Suggestion::completion`]). In
/// [`CommandBarMode::Actions`] the first row is the action that fits best.
///
/// Without a text, the most recent tabs come first, or every action in the `Actions` mode.
pub fn suggest(request: &OmniboxRequest<'_>, candidates: &Candidates<'_>) -> Vec<Suggestion> {
    let is_blank = request.text.trim().is_empty();
    let (primary, others) = match request.mode {
        CommandBarMode::Actions if is_blank => (Vec::new(), all_actions(candidates)),
        CommandBarMode::Actions => {
            let query = Query::new(request.text);
            let mut rows = action_rows(&query, candidates);
            rows.extend(space_rows(&query, candidates));
            (Vec::new(), rows)
        }
        // An engine was picked and waits for a query.
        _ if is_blank && request.engine.is_some() => (Vec::new(), Vec::new()),
        _ if is_blank => (Vec::new(), recent_rows(request, candidates)),
        _ => (
            primary_rows(request, candidates),
            matching_rows(request, candidates),
        ),
    };
    let quota = if is_blank {
        Quota::unlimited()
    } else {
        Quota::halves(request.limit)
    };
    assemble(primary, others, request.limit, quota)
}

fn all_actions(candidates: &Candidates<'_>) -> Vec<Row> {
    let actions = candidates.actions.iter().map(|action| Suggestion {
        subtitle: action.shortcut.to_owned(),
        ..Suggestion::new(SuggestionTarget::Action { id: action.id }, action.label)
    });
    let spaces = candidates.spaces.iter().map(|space| Suggestion {
        icon: Some(space.icon.to_owned()),
        ..Suggestion::new(SuggestionTarget::Space { space: space.space }, space.name)
    });
    in_order(actions.chain(spaces).map(Row::new))
}

/// The tabs used last, then the pages visited most, then actions for a brand new user.
fn recent_rows(request: &OmniboxRequest<'_>, candidates: &Candidates<'_>) -> Vec<Row> {
    let mut tabs: Vec<_> = candidates.tabs.iter().collect();
    tabs.sort_by_key(|tab| std::cmp::Reverse(tab.last_active_at));
    let tabs = tabs.into_iter().map(|tab| {
        let target = SuggestionTarget::Tab {
            tab: tab.tab,
            space: tab.space,
        };
        let page = Page::new(tab.title, tab.url, tab.favicon);
        Row::tab(page.row(target, 0.0, None), tab.url)
    });

    let habit = |entry: &crate::library::HistoryEntry| {
        frecency(entry.visit_count, entry.visited_at, candidates.now)
    };
    let mut history: Vec<_> = candidates.history.iter().collect();
    history.sort_by(|a, b| habit(b).total_cmp(&habit(a)));
    history.truncate(request.limit.saturating_mul(4));
    let history = history.into_iter().map(|entry| {
        let page = Page::new(&entry.title, &entry.url, entry.favicon.as_deref());
        let url = entry.url.clone();
        Row::new(page.row(SuggestionTarget::History { url }, 0.0, None))
    });

    let actions = if request.mode == CommandBarMode::NewTab {
        all_actions(candidates)
    } else {
        Vec::new()
    };
    in_order(tabs.chain(history).chain(actions))
}

/// Gives scores that keep the rows as they are.
fn in_order(rows: impl Iterator<Item = Row>) -> Vec<Row> {
    rows.enumerate()
        .map(|(index, mut row)| {
            row.suggestion.score = -(index as f32);
            row
        })
        .collect()
}

#[cfg(test)]
#[path = "suggest_tests.rs"]
mod tests;
