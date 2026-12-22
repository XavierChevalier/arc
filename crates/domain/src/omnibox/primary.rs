//! What Enter does: the first row, and its closest alternatives.

use super::completion::complete;
use super::dedupe::address_key;
use super::discretion::{is_confidential, may_become_an_address};
use super::keyword::{KeywordMatch, engine_for_keyword};
use super::rows::Row;
use super::{Candidates, CommandBarMode, OmniboxRequest, Suggestion, SuggestionTarget, calculator};
use crate::settings::SearchEngine;
use crate::web_address::{TypedInput, TypingContext, classify, display_address};

const FIRST: f32 = 1_000.0;
/// What the text says literally, when Enter follows a completion instead.
const LITERAL: f32 = 900.0;
const RESULT: f32 = 800.0;
/// Searching for what looks like an address: rarely wanted, so good matches go before.
const UNLIKELY_SEARCH: f32 = 45.0;

/// Longer texts are pastes, not questions.
const LONGEST_QUESTION: usize = 200;

/// Never empty for a non-blank text, unless the user removed every search engine.
pub(super) fn primary_rows(request: &OmniboxRequest<'_>, candidates: &Candidates<'_>) -> Vec<Row> {
    let text = request.text.trim();
    let picked = request.engine.and_then(|id| candidates.engine(id));
    if let Some(engine) = picked {
        return vec![Row::new(search_row(engine, text, FIRST))];
    }

    let completed = request
        .complete_inline
        .then(|| completed_row(request.text, candidates))
        .flatten();
    let literal_score = if completed.is_some() { LITERAL } else { FIRST };
    let result = calculator::evaluate(text).map(|result| result_row(result, text));
    completed
        .into_iter()
        .chain(literal_rows(text, literal_score, request, candidates))
        .chain(result)
        .map(Row::new)
        .collect()
}

/// What to ask an engine for completions.
#[derive(Clone, Debug, PartialEq)]
pub struct RemoteQuery<'a> {
    pub engine: &'a SearchEngine,
    pub query: String,
}

/// The question whose answer goes in [`Candidates::remote`], if there is one to ask.
///
/// Addresses and what may become one, paths, secrets and long pasted texts stay here: they are
/// nobody else's business.
pub fn remote_query<'a>(
    request: &OmniboxRequest<'_>,
    candidates: &Candidates<'a>,
) -> Option<RemoteQuery<'a>> {
    let context = typing_context(request);
    if request.mode == CommandBarMode::Actions
        || request.text.len() > LONGEST_QUESTION
        || is_confidential(request.text, context)
    {
        return None;
    }
    let picked = request.engine.and_then(|id| candidates.engine(id));
    let (engine, query) = match (picked, classify(request.text, context)) {
        (Some(engine), _) => (engine, request.text.trim().to_owned()),
        (None, TypedInput::Search(query)) => match named_engine(&query, candidates) {
            Some(found) => (found.engine, found.query.to_owned()),
            None if may_become_an_address(&query) => return None,
            None => (candidates.default_engine()?, query),
        },
        (None, _) => return None,
    };
    (!query.is_empty()).then_some(RemoteQuery { engine, query })
}

/// The engine that answers the text: the one picked, the one named by its keyword, or the
/// default one.
pub(super) fn active_engine<'a>(
    request: &OmniboxRequest<'_>,
    candidates: &Candidates<'a>,
) -> Option<&'a SearchEngine> {
    let picked = request.engine.and_then(|id| candidates.engine(id));
    picked
        .or_else(|| named_engine(request.text, candidates).map(|found| found.engine))
        .or_else(|| candidates.default_engine())
}

fn named_engine<'t, 'a>(
    text: &'t str,
    candidates: &Candidates<'a>,
) -> Option<KeywordMatch<'t, 'a>> {
    engine_for_keyword(text, candidates.engines).filter(|found| !found.query.is_empty())
}

fn typing_context<'a>(request: &OmniboxRequest<'a>) -> TypingContext<'a> {
    TypingContext {
        https_first: request.https_first,
        home: request.home,
    }
}

fn literal_rows(
    text: &str,
    score: f32,
    request: &OmniboxRequest<'_>,
    candidates: &Candidates<'_>,
) -> Vec<Suggestion> {
    let default_search = |query: &str, score| {
        candidates
            .default_engine()
            .map(|engine| search_row(engine, query, score))
    };
    let query = match classify(text, typing_context(request)) {
        TypedInput::Address(url)
        | TypedInput::File(url)
        | TypedInput::External(url)
        | TypedInput::Internal(url) => {
            // Nobody who wrote a scheme meant to search.
            let search = (!text.contains("://"))
                .then(|| default_search(text, UNLIKELY_SEARCH))
                .flatten();
            return [Some(navigation_row(url, score, candidates)), search]
                .into_iter()
                .flatten()
                .collect();
        }
        TypedInput::Search(query) => query,
    };
    let keyword =
        named_engine(&query, candidates).map(|found| search_row(found.engine, found.query, score));
    let whole_score = if keyword.is_some() {
        UNLIKELY_SEARCH
    } else {
        score
    };
    keyword
        .into_iter()
        .chain(default_search(&query, whole_score))
        .collect()
}

fn completed_row(typed: &str, candidates: &Candidates<'_>) -> Option<Suggestion> {
    let completion = complete(typed, candidates.history, candidates.now)?;
    let mut row = navigation_row(completion.url, FIRST, candidates);
    row.completion = Some(completion.suffix);
    Some(row)
}

fn navigation_row(url: String, score: f32, candidates: &Candidates<'_>) -> Suggestion {
    let title = display_address(&url);
    let key = address_key(&url);
    let known = candidates
        .history
        .iter()
        .find(|entry| address_key(&entry.url) == key);
    let subtitle = known.map(|entry| entry.title.clone()).unwrap_or_default();
    let icon = known.and_then(|entry| entry.favicon.clone());
    Suggestion {
        subtitle,
        icon,
        score,
        ..Suggestion::new(SuggestionTarget::Navigate { url }, title)
    }
}

pub(super) fn search_row(engine: &SearchEngine, query: &str, score: f32) -> Suggestion {
    let target = SuggestionTarget::Search {
        url: engine.search_address(query),
        query: query.to_owned(),
        engine: engine.id.clone(),
    };
    Suggestion {
        subtitle: engine.name.clone(),
        score,
        ..Suggestion::new(target, query)
    }
}

fn result_row(result: String, expression: &str) -> Suggestion {
    let title = result.clone();
    Suggestion {
        subtitle: expression.to_owned(),
        score: RESULT,
        ..Suggestion::new(SuggestionTarget::Calculation { result }, title)
    }
}
