//! "w rust": the first word names an engine, the rest is for it.

use crate::settings::SearchEngine;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KeywordMatch<'t, 'e> {
    pub engine: &'e SearchEngine,
    /// What follows the keyword. Empty when only the keyword is typed: Tab then picks the
    /// engine.
    pub query: &'t str,
}

/// Is the text the keyword of an engine, alone or followed by a query? The full name of an
/// engine is recognised as well, but only alone: people search for "google maps".
pub fn engine_for_keyword<'t, 'e>(
    text: &'t str,
    engines: &'e [SearchEngine],
) -> Option<KeywordMatch<'t, 'e>> {
    let text = text.trim_start();
    let (first, query) = text.split_once(char::is_whitespace).unwrap_or((text, ""));
    let query = query.trim();
    let same = |name: &str| !first.is_empty() && name.to_lowercase() == first.to_lowercase();
    engines
        .iter()
        .find(|engine| same(&engine.keyword))
        .or_else(|| {
            engines
                .iter()
                .find(|engine| query.is_empty() && same(&engine.name))
        })
        .map(|engine| KeywordMatch { engine, query })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::Settings;

    /// Engine and query, joined to be easy to read.
    fn found(text: &str) -> Option<String> {
        let engines = Settings::default().search_engines;
        engine_for_keyword(text, &engines).map(|m| format!("{}: {}", m.engine.id, m.query))
    }

    #[test]
    fn the_first_word_picks_the_engine() {
        assert_eq!(found("w rust  book ").unwrap(), "wikipedia: rust  book");
        assert_eq!(found("YT cats").unwrap(), "youtube: cats");
        assert_eq!(found("w").unwrap(), "wikipedia: ");
        assert_eq!(found("wiki rust"), None);
        assert_eq!(found(" "), None);
    }

    #[test]
    fn the_name_of_an_engine_counts_only_alone() {
        assert_eq!(found("Wikipedia").unwrap(), "wikipedia: ");
        assert_eq!(found("google maps"), None);
    }
}
