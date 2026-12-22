//! Selectors of hidden elements come from the element picker, from the user, or from a shared
//! file. They end up in a style sheet: a selector must never be able to be more than a selector.

const MAX_LENGTH: usize = 1_000;
const MAX_NESTING: usize = 16;
const COMBINATORS: [char; 4] = [',', '>', '+', '~'];

/// The selector without surrounding spaces, or `None` when it could end the rule it is written
/// in, open a comment, or close the style element.
///
/// This is a filter, not a CSS parser: a selector that is safe but meaningless is accepted, and
/// the page ignores its rule.
pub fn safe_selector(raw: &str) -> Option<&str> {
    let selector = raw.trim();
    let complete = !selector.is_empty()
        && selector.len() <= MAX_LENGTH
        && !selector.starts_with(COMBINATORS)
        && !selector.ends_with(COMBINATORS);
    (complete && is_contained(selector)).then_some(selector)
}

fn is_contained(selector: &str) -> bool {
    let mut open: Vec<char> = Vec::new();
    let mut quote = None;
    let mut chars = selector.chars();
    while let Some(c) = chars.next() {
        // Refused even between quotes: an HTML parser looking for `</style>` ignores quotes, and
        // a line break ends a CSS string.
        if c == '<' || c.is_control() {
            return false;
        }
        if c == '\\' {
            match chars.next() {
                Some(escaped) if escaped != '<' && !escaped.is_control() => continue,
                _ => return false,
            }
        }
        if let Some(mark) = quote {
            if c == mark {
                quote = None;
            }
            continue;
        }
        match c {
            '"' | '\'' if !open.is_empty() => quote = Some(c),
            '(' if open.len() < MAX_NESTING => open.push(')'),
            '[' if open.len() < MAX_NESTING => open.push(']'),
            ')' | ']' if open.pop() == Some(c) => {}
            _ if is_plain(c) => {}
            _ => return false,
        }
    }
    open.is_empty() && quote.is_none()
}

/// Characters that mean nothing special outside of a selector. Everything else is refused: `{`,
/// `}`, `;`, `@`, `/`, `!`…
fn is_plain(c: char) -> bool {
    c.is_alphanumeric()
        || !c.is_ascii()
        || matches!(
            c,
            '-' | '_' | '*' | '#' | '.' | ':' | ' ' | ',' | '>' | '+' | '~' | '|' | '=' | '^' | '$'
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn selectors_of_real_pages_are_accepted() {
        for selector in [
            "#comments",
            "aside.promo > div:nth-child(2n + 1)",
            r#"a[href^="https://ads.example/{id}"] ~ p"#,
            r".md\:flex",
            r"#\31 23",
            ":is(header, footer):not([data-keep='yes'])",
            "svg|circle",
            "main *::before",
            "#réglages",
        ] {
            assert_eq!(safe_selector(selector), Some(selector));
        }
    }

    #[test]
    fn surrounding_spaces_are_removed() {
        assert_eq!(safe_selector("  .ad \n"), Some(".ad"));
    }

    #[test]
    fn a_selector_cannot_end_its_rule_or_its_style_element() {
        for selector in [
            "a{color:red} b",
            "a} body{display:none",
            "a; @import url(//evil.test)",
            "@media print",
            "a /* b",
            "a */ b",
            "</style><script>",
            r"a\</style>",
            r#"[title="</style>"]"#,
            "a !important",
            "a\u{0}b",
        ] {
            assert_eq!(safe_selector(selector), None, "{selector}");
        }
    }

    #[test]
    fn what_is_left_open_would_swallow_the_rest_of_the_sheet() {
        for selector in [
            "a:not(.b",
            "a)",
            "[title=\"x]",
            "[title='x\n']",
            "a[b)",
            "\"a\"",
            r"a\",
        ] {
            assert_eq!(safe_selector(selector), None, "{selector}");
        }
    }

    #[test]
    fn empty_dangling_and_enormous_selectors_are_refused() {
        for selector in ["", "  ", ", a", "a >"] {
            assert_eq!(safe_selector(selector), None, "{selector}");
        }
        assert_eq!(safe_selector(&"a".repeat(MAX_LENGTH + 1)), None);
        assert_eq!(safe_selector(&"(".repeat(100)), None);
    }

    proptest! {
        #[test]
        fn a_safe_selector_has_no_brace_outside_quotes(
            raw in r#"[a-z.#{}()\[\]"'\\;@/* <>=-]{0,20}"#
        ) {
            if let Some(selector) = safe_selector(&raw) {
                prop_assert!(!selector.contains('<') && !selector.contains("/*"));
                let mut quote = None;
                let mut escaped = false;
                for c in selector.chars() {
                    if escaped {
                        escaped = false;
                    } else if c == '\\' {
                        escaped = true;
                    } else if quote == Some(c) {
                        quote = None;
                    } else if quote.is_none() {
                        prop_assert!(!matches!(c, '{' | '}' | ';' | '@'), "{}", selector);
                        if matches!(c, '"' | '\'') {
                            quote = Some(c);
                        }
                    }
                }
                prop_assert!(quote.is_none() && !escaped);
            }
        }
    }
}
