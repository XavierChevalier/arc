//! The list under the field, and the highlight in it.

use super::{CommandBar, bar_of, candidates};
use crate::core::Context;
use crate::effect::{Effect, HistoryRequest};
use crate::ports::storage::HistoryDeletion;
use crate::state::Window;
use solstice_domain::omnibox::{Suggestion, SuggestionTarget};

/// Computes the rows again. The highlighted one and those above stay if the user chose it: Enter
/// may already be on its way.
pub(super) fn refresh(ctx: &mut Context<'_>) {
    let Some(window) = ctx.window() else {
        return;
    };
    let Some(bar) = window.command_bar() else {
        return;
    };
    let fresh = candidates::suggestions(ctx.state, ctx.words, window, bar, ctx.now);
    let limit = candidates::limit(bar);
    if let Some(bar) = bar_of(ctx.window_mut()) {
        if bar.moved {
            bar.suggestions.truncate(bar.selected + 1);
            fill(&mut bar.suggestions, fresh, limit);
        } else {
            bar.suggestions = fresh;
        }
        bar.selected = bar.selected.min(bar.suggestions.len().saturating_sub(1));
    }
}

fn fill(rows: &mut Vec<Suggestion>, fresh: Vec<Suggestion>, limit: usize) {
    for row in fresh {
        if rows.len() >= limit {
            return;
        }
        if !rows.iter().any(|kept| leads_to_same(kept, &row)) {
            // Only the first row completes the field.
            rows.push(Suggestion {
                completion: None,
                ..row
            });
        }
    }
}

fn leads_to_same(a: &Suggestion, b: &Suggestion) -> bool {
    a.target == b.target || address(a).is_some_and(|url| address(b) == Some(url))
}

fn address(row: &Suggestion) -> Option<&str> {
    match &row.target {
        SuggestionTarget::Navigate { url }
        | SuggestionTarget::Search { url, .. }
        | SuggestionTarget::History { url }
        | SuggestionTarget::Archived { url, .. } => Some(url),
        _ => None,
    }
}

/// Moves the highlight to the row that `choose` finds from the current one and their number.
pub(super) fn highlight(ctx: &mut Context<'_>, choose: impl Fn(usize, usize) -> usize) {
    if let Some(bar) = bar_of(ctx.window_mut())
        && !bar.suggestions.is_empty()
    {
        let wanted = choose(bar.selected, bar.suggestions.len());
        if wanted < bar.suggestions.len() {
            bar.selected = wanted;
            bar.moved = true;
        }
    }
}

/// Removes a page from the history, and its row.
pub(super) fn forget(ctx: &mut Context<'_>, index: usize) {
    let profile = ctx
        .window()
        .and_then(|window| ctx.state.active_profile(window));
    let bar = ctx.window().and_then(Window::command_bar);
    let page = bar.and_then(|bar| page_of_history(bar, index));
    let (Some(profile), Some(page)) = (profile, page) else {
        return;
    };
    ctx.effect(Effect::History(HistoryRequest::Delete {
        profile,
        what: HistoryDeletion::Entry(page),
    }));
    if let Some(bar) = bar_of(ctx.window_mut()) {
        bar.history.retain(|entry| entry.id != page);
        bar.suggestions.remove(index);
        if index < bar.selected {
            bar.selected -= 1;
        }
    }
    refresh(ctx);
}

fn page_of_history(bar: &CommandBar, index: usize) -> Option<i64> {
    let SuggestionTarget::History { url } = &bar.suggestions.get(index)?.target else {
        return None;
    };
    let page = bar.history.iter().find(|entry| entry.url == *url)?;
    Some(page.id)
}
