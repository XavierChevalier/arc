//! Turning addresses and typed words into what the full-text index understands.

use percent_encoding::percent_decode_str;
use solstice_domain::ids::ProfileId;
use std::fmt::Write as _;

/// What of an address is worth searching: everything has a scheme, and most a `www`.
pub(super) fn searchable_address(url: &str) -> String {
    percent_decode_str(without_prefix(url))
        .decode_utf8_lossy()
        .into_owned()
}

fn without_prefix(address: &str) -> &str {
    let address = address.split_once("://").map_or(address, |(_, rest)| rest);
    address.strip_prefix("www.").unwrap_or(address)
}

/// A full-text query for places of `profile` that contain every word of `text`, the last letters
/// of each possibly missing. `None` when `text` has nothing to search for.
pub(super) fn match_expression(profile: ProfileId, text: &str) -> Option<String> {
    let mut words = text
        .split_whitespace()
        .map(searchable_address)
        // Quoted, so that nothing typed is taken for an operator.
        .map(|word| word.replace('"', " "))
        .filter(|word| word.chars().any(char::is_alphanumeric));
    let mut expression = format!(
        "profile : \"{}\" AND {{title address}} : (\"{}\" *",
        profile.0,
        words.next()?
    );
    for word in words {
        // Writing to a string cannot fail.
        let _ = write!(expression, " AND \"{word}\" *");
    }
    expression.push(')');
    Some(expression)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_scheme_and_www_are_not_searched() {
        assert_eq!(
            searchable_address("https://www.example.com/a?b=c"),
            "example.com/a?b=c"
        );
    }

    #[test]
    fn encoded_letters_are_searched_as_written() {
        assert_eq!(
            searchable_address("https://fr.example.org/wiki/%C3%89t%C3%A9"),
            "fr.example.org/wiki/Été"
        );
    }

    #[test]
    fn punctuation_alone_is_nothing_to_search_for() {
        assert_eq!(match_expression(ProfileId(1), " -- \"\" * "), None);
    }
}
