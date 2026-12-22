//! Links for people who write in Markdown.

use super::display::display_address;

/// `[title](address)`, with whatever would break the link escaped. Without a title, the address
/// itself is the text.
pub fn markdown_link(title: &str, url: &str) -> String {
    let title = title.split_whitespace().collect::<Vec<_>>().join(" ");
    let text = if title.is_empty() {
        display_address(url)
    } else {
        title
    };
    format!("[{}]({})", escaped_text(&text), escaped_target(url.trim()))
}

fn escaped_text(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for c in text.chars() {
        if matches!(
            c,
            '\\' | '[' | ']' | '*' | '_' | '`' | '<' | '>' | '~' | '|'
        ) {
            escaped.push('\\');
        }
        escaped.push(c);
    }
    escaped
}

/// Percent-encoding rather than backslashes: the address stays valid once copied out again.
fn escaped_target(url: &str) -> String {
    let mut escaped = String::with_capacity(url.len());
    for c in url.chars() {
        match c {
            '(' => escaped.push_str("%28"),
            ')' => escaped.push_str("%29"),
            '<' => escaped.push_str("%3C"),
            '>' => escaped.push_str("%3E"),
            '\\' => escaped.push_str("%5C"),
            ' ' => escaped.push_str("%20"),
            // A line break would end the link; no valid address holds one.
            c if c.is_control() => {}
            c => escaped.push(c),
        }
    }
    escaped
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn a_link_has_its_title_and_its_address() {
        assert_eq!(
            markdown_link("Rust", "https://www.rust-lang.org/"),
            "[Rust](https://www.rust-lang.org/)"
        );
    }

    #[test]
    fn characters_with_a_meaning_are_escaped() {
        assert_eq!(
            markdown_link("a [b]\n *c*", "https://e.org/Rust_(language)"),
            r"[a \[b\] \*c\*](https://e.org/Rust_%28language%29)"
        );
    }

    #[test]
    fn a_page_without_title_is_named_by_its_address() {
        assert_eq!(
            markdown_link(" ", "https://example.com/a"),
            "[example.com/a](https://example.com/a)"
        );
    }

    proptest! {
        #[test]
        fn nothing_can_close_the_link_early(title in "\\PC{0,20}", path in "[a-z()\\[\\] <>\\\\\n]{0,20}") {
            let link = markdown_link(&title, &format!("https://example.com/{path}"));
            let (text, target) = link.rsplit_once("](").unwrap();
            prop_assert!(!target[..target.len() - 1].contains(['(', ')', ' ', '\n', '<', '>']));
            let mut unescaped = text[1..].replace(r"\\", "").replace(r"\]", "");
            unescaped = unescaped.replace(r"\[", "");
            prop_assert!(!unescaped.contains([']', '[']), "{}", link);
        }
    }
}
