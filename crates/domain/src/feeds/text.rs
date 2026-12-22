//! Titles as a row can show them.

use crate::markup::{Token, decode_entities, one_line, tokens};

pub(super) const MAX_TITLE_CHARS: usize = 300;

/// Elements found in titles and summaries. Anything else between angle brackets is more likely
/// what the title talks about: "Why `Vec<String>` grows".
const INLINE: &str = "a abbr b cite code em font i kbd mark q s small span strong sub sup tt u";
const BLOCK: &str = "blockquote br div figure h1 h2 h3 h4 h5 h6 hr img li ol p pre table td tr ul";

/// The text of a fragment of HTML, on one line.
pub(super) fn plain_text(html: &str) -> String {
    let mut text = String::with_capacity(html.len());
    for token in tokens(html) {
        match token {
            Token::Text(part) => text.push_str(&decode_entities(part)),
            Token::Open(tag) if !is_element(tag.name) => {
                text.push('<');
                text.push_str(tag.name);
                text.push('>');
            }
            Token::Close(name) if !is_element(name) => {
                text.push_str("</");
                text.push_str(name);
                text.push('>');
            }
            Token::Open(tag) if listed(BLOCK, tag.name) => text.push(' '),
            Token::Close(name) if listed(BLOCK, name) => text.push(' '),
            Token::Open(_) | Token::Close(_) => {}
        }
    }
    shortened(&one_line(&text), MAX_TITLE_CHARS)
}

/// At most `limit` characters, with an ellipsis when something is missing.
pub(super) fn shortened(text: &str, limit: usize) -> String {
    if text.chars().nth(limit).is_none() {
        return text.to_owned();
    }
    let kept: String = text.chars().take(limit.saturating_sub(1)).collect();
    format!("{}…", kept.trim_end())
}

fn is_element(name: &str) -> bool {
    listed(INLINE, name) || listed(BLOCK, name)
}

fn listed(list: &str, name: &str) -> bool {
    list.split_ascii_whitespace()
        .any(|element| element.eq_ignore_ascii_case(name))
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn formatting_is_removed_and_blocks_are_separated() {
        let html = "<p>One <b>bold</b>&nbsp;word</p><p>caf&eacute;</p>";
        assert_eq!(plain_text(html), "One bold word café");
        assert_eq!(plain_text("One<br>two<img src=a>three"), "One two three");
    }

    #[test]
    fn code_in_a_title_is_not_mistaken_for_formatting() {
        for title in ["Why Vec<String> grows", "a < b & c", "A tale of </section>"] {
            assert_eq!(plain_text(title), title);
        }
    }

    #[test]
    fn a_long_title_is_cut_with_an_ellipsis() {
        assert_eq!(shortened("ééé ééé", 5), "ééé…");
        assert_eq!(shortened("ééé", 3), "ééé");
    }

    proptest! {
        #[test]
        fn a_title_always_fits(html in any::<String>()) {
            prop_assert!(plain_text(&html).chars().count() <= MAX_TITLE_CHARS);
        }
    }
}
