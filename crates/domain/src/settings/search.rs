//! Search engines: finding one, asking it something, adding one.

use super::{SearchEngine, Settings};
use crate::web_address::{TypedInput, TypingContext, classify, host_of};
use std::borrow::Cow;
use thiserror::Error;
use url::form_urlencoded;

const QUERY_MARK: &str = "%s";
/// The same mark in the vocabulary of `OpenSearch` descriptions, which people paste.
const OPENSEARCH_MARK: &str = "{searchTerms}";

/// Enough to fill any list; protects from an endpoint that answers with a flood.
const MAX_SUGGESTIONS: usize = 20;
const MAX_SUGGESTION_CHARS: usize = 200;

impl SearchEngine {
    /// The address that shows the results for `query`.
    pub fn search_address(&self, query: &str) -> String {
        fill(&self.search_url, query)
    }

    /// The address that answers with completions of `query`, if the engine has one.
    pub fn suggest_address(&self, query: &str) -> Option<String> {
        self.suggest_url
            .as_deref()
            .map(|template| fill(template, query))
    }
}

impl Settings {
    pub fn engine(&self, id: &str) -> Option<&SearchEngine> {
        self.search_engines.iter().find(|engine| engine.id == id)
    }

    /// The chosen engine, or the first one when the chosen one was removed. `None` only when the
    /// user removed them all.
    pub fn default_engine(&self) -> Option<&SearchEngine> {
        self.engine(&self.default_search_engine)
            .or_else(|| self.search_engines.first())
    }

    pub fn engine_by_keyword(&self, keyword: &str) -> Option<&SearchEngine> {
        let keyword = keyword.trim().to_lowercase();
        self.search_engines
            .iter()
            .find(|engine| !keyword.is_empty() && engine.keyword.to_lowercase() == keyword)
    }

    /// Checks what the user typed in the "add an engine" form, or in the form that edits the
    /// engine `replacing`, and tidies it.
    pub fn check_engine(
        &self,
        draft: &EngineDraft,
        replacing: Option<&str>,
    ) -> Result<SearchEngine, EngineError> {
        let name = draft.name.trim();
        if name.is_empty() {
            return Err(EngineError::MissingName);
        }
        let keyword = draft.keyword.trim();
        if keyword.is_empty() {
            return Err(EngineError::MissingKeyword);
        }
        if keyword.contains(char::is_whitespace) {
            return Err(EngineError::KeywordWithSpaces);
        }
        if let Some(owner) = self.engine_by_keyword(keyword)
            && Some(owner.id.as_str()) != replacing
        {
            return Err(EngineError::KeywordTaken {
                engine: owner.name.clone(),
            });
        }
        let search_url = checked_template(&draft.search_url).map_err(EngineError::SearchAddress)?;
        let suggest_url = match draft.suggest_url.trim() {
            "" => None,
            template => Some(checked_template(template).map_err(EngineError::SuggestAddress)?),
        };
        Ok(SearchEngine {
            id: replacing.map_or_else(|| self.free_engine_id(keyword), Into::into),
            name: name.into(),
            keyword: keyword.into(),
            search_url,
            suggest_url,
        })
    }

    fn free_engine_id(&self, keyword: &str) -> String {
        let base = keyword.to_lowercase();
        let mut id = base.clone();
        let mut number = 1;
        while self.engine(&id).is_some() {
            number += 1;
            id = format!("{base}-{number}");
        }
        id
    }
}

/// The fields of the form that adds or edits an engine, as typed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EngineDraft {
    pub name: String,
    pub keyword: String,
    pub search_url: String,
    /// Empty when the engine has none.
    pub suggest_url: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum EngineError {
    #[error("the engine needs a name")]
    MissingName,
    #[error("the engine needs a keyword")]
    MissingKeyword,
    #[error("a keyword is a single word")]
    KeywordWithSpaces,
    #[error("{engine} already uses this keyword")]
    KeywordTaken { engine: String },
    #[error("search address: {0}")]
    SearchAddress(TemplateError),
    #[error("suggestion address: {0}")]
    SuggestAddress(TemplateError),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
pub enum TemplateError {
    #[error("not a web address")]
    NotAnAddress,
    /// The query must appear in the path or after it, never choose the host.
    #[error("%s must stand for the query, after the name of the site")]
    MissingQuery,
}

fn checked_template(template: &str) -> Result<String, TemplateError> {
    let template = template.trim().replace(OPENSEARCH_MARK, QUERY_MARK);
    let TypedInput::Address(url) = classify(&template, TypingContext::default()) else {
        return Err(TemplateError::NotAnAddress);
    };
    if host_of(&url).is_none() {
        return Err(TemplateError::NotAnAddress);
    }
    if url.contains(QUERY_MARK) {
        Ok(url)
    } else {
        Err(TemplateError::MissingQuery)
    }
}

fn fill(template: &str, query: &str) -> String {
    let mut parts = template.split(QUERY_MARK);
    let mut address = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        address.push_str(&encoded(query, is_in_query(&address)));
        address.push_str(part);
    }
    address
}

fn is_in_query(before: &str) -> bool {
    before.contains('?') && !before.contains('#')
}

/// In the query part a space is written `+`; anywhere else that would be a real plus sign.
fn encoded(query: &str, in_query: bool) -> String {
    let form: String = form_urlencoded::byte_serialize(query.trim().as_bytes()).collect();
    if in_query {
        form
    } else {
        form.replace('+', "%20")
    }
}

#[derive(Debug, Error)]
pub enum SuggestionsError {
    #[error("not JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("not in the OpenSearch suggestion format")]
    Format,
}

/// Reads an answer in the `OpenSearch` suggestion format: `["query", ["one", "two"], …]`.
pub fn parse_suggestions(json: &str) -> Result<Vec<String>, SuggestionsError> {
    let answer: serde_json::Value = serde_json::from_str(json)?;
    let completions = answer
        .get(1)
        .and_then(serde_json::Value::as_array)
        .ok_or(SuggestionsError::Format)?;
    let mut suggestions: Vec<String> = Vec::new();
    for completion in completions.iter().filter_map(serde_json::Value::as_str) {
        let tidy = tidied(completion);
        if !tidy.is_empty() && !suggestions.iter().any(|known| *known == tidy) {
            suggestions.push(tidy.into_owned());
        }
        if suggestions.len() == MAX_SUGGESTIONS {
            break;
        }
    }
    Ok(suggestions)
}

/// Suggestions come from the network: no control characters, no endless text.
fn tidied(text: &str) -> Cow<'_, str> {
    let is_clean = !text.contains(char::is_control) && text.len() <= MAX_SUGGESTION_CHARS;
    if is_clean {
        return Cow::Borrowed(text.trim());
    }
    let kept: String = text
        .chars()
        .filter(|c| !c.is_control())
        .take(MAX_SUGGESTION_CHARS)
        .collect();
    Cow::Owned(kept.trim().to_owned())
}

#[cfg(test)]
#[path = "search_tests.rs"]
mod tests;
