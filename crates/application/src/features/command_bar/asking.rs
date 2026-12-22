//! Questions sent outside while the user types: to the history, and to the search engine.
//!
//! What was received before stays until the next answer, or the list would blink at each letter.

use super::{CommandBar, bar_of, candidates};
use crate::asks::{AskId, Purpose};
use crate::core::Context;
use crate::effect::{Effect, HistoryRequest, SystemRequest};
use crate::ports::system::{FetchPurpose, FetchRequest, Fetched};
use crate::reply::Reply;
use crate::state::{State, Window, WindowKind};
use solstice_domain::omnibox::CommandBarMode;
use solstice_domain::settings::parse_suggestions;

/// Enough for the ranking of the domain to have a choice.
const PAGES: usize = 100;

pub(super) fn ask(ctx: &mut Context<'_>) {
    stop(ctx);
    // Nothing typed in a private window may be found again, here or elsewhere.
    let is_private = ctx
        .window()
        .is_none_or(|window| window.kind == WindowKind::Private);
    if !is_private {
        ask_history(ctx);
        ask_engine(ctx);
    }
}

/// Answers still on their way are about a text that is no longer there.
pub(super) fn stop(ctx: &mut Context<'_>) {
    let Some(bar) = bar_of(ctx.window_mut()) else {
        return;
    };
    let (history, remote) = (bar.history_ask.take(), bar.remote_ask.take());
    if let Some(ask) = history {
        ctx.state.asks.forget(ask);
    }
    if let Some(ask) = remote {
        ctx.state.asks.forget(ask);
        ctx.system(SystemRequest::CancelFetch(ask));
    }
}

fn ask_history(ctx: &mut Context<'_>) {
    let Some(window) = ctx.window() else {
        return;
    };
    let text = window
        .command_bar()
        .filter(|bar| bar.mode != CommandBarMode::Actions)
        .map(|bar| bar.text.clone());
    let (Some(text), Some(profile)) = (text, ctx.state.active_profile(window)) else {
        return;
    };
    let ask = ctx.ask(Purpose::HistorySuggestions(ctx.window));
    ctx.effect(Effect::History(HistoryRequest::Suggest {
        ask,
        profile,
        text,
        limit: PAGES,
    }));
    if let Some(bar) = bar_of(ctx.window_mut()) {
        bar.history_ask = Some(ask);
    }
}

/// What to ask the search engine.
struct Question {
    url: String,
    query: String,
}

fn ask_engine(ctx: &mut Context<'_>) {
    let bar = ctx.window().and_then(Window::command_bar);
    let question = bar.and_then(|bar| question(ctx.state, bar));
    let ask = question
        .as_ref()
        .map(|_| ctx.ask(Purpose::RemoteSuggestions(ctx.window)));
    if let Some(bar) = bar_of(ctx.window_mut()) {
        bar.remote_ask = ask;
        let query = question.as_ref().map(|question| question.query.as_str());
        bar.remote
            .retain(|completion| query.is_some_and(|query| continues(completion, query)));
    }
    if let (Some(ask), Some(Question { url, .. })) = (ask, question) {
        ctx.system(SystemRequest::Fetch {
            ask,
            request: FetchRequest {
                url,
                purpose: FetchPurpose::SearchSuggestions,
                from_page: None,
            },
        });
    }
}

/// `None` when the text must stay on the computer, or when nobody could complete it.
fn question(state: &State, bar: &CommandBar) -> Option<Question> {
    if !state.settings.search_suggestions {
        return None;
    }
    let remote = candidates::remote_query(state, bar)?;
    Some(Question {
        url: remote.engine.suggest_address(&remote.query)?,
        query: remote.query,
    })
}

/// A completion of a shorter text is still good if it starts with the longer one.
fn continues(completion: &str, query: &str) -> bool {
    completion.to_lowercase().starts_with(&query.to_lowercase())
}

/// Takes an answer in. Returns whether there is something new to show.
pub(super) fn receive(ctx: &mut Context<'_>, ask: AskId, reply: Reply) -> bool {
    let Some(bar) = bar_of(ctx.window_mut()) else {
        return false;
    };
    match reply {
        Reply::Suggested(entries) if bar.history_ask == Some(ask) => {
            bar.history_ask = None;
            bar.history = entries;
            true
        }
        Reply::Fetched(answer) if bar.remote_ask == Some(ask) => {
            bar.remote_ask = None;
            // A search engine that does not answer is not worth a message.
            let Some(completions) = answer.ok().as_ref().and_then(completions) else {
                return false;
            };
            bar.remote = completions;
            true
        }
        _ => false,
    }
}

fn completions(answer: &Fetched) -> Option<Vec<String>> {
    parse_suggestions(&String::from_utf8_lossy(&answer.bytes)).ok()
}
