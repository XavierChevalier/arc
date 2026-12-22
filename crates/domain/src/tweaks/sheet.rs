//! Writing CSS that can be embedded anywhere.

use std::fmt::Write;

/// A style sheet under construction.
#[derive(Debug, Default)]
pub(super) struct Sheet(String);

impl Sheet {
    /// Adds a rule that wins over the ones of the site. `selector` and the declarations are
    /// written by us, or went through [`super::safe_selector`].
    pub(super) fn rule(&mut self, selector: &str, declarations: &[(&str, &str)]) {
        self.0.push_str(selector);
        self.0.push('{');
        for (property, value) in declarations {
            self.0.push_str(property);
            self.0.push(':');
            self.0.push_str(value);
            self.0.push_str("!important;");
        }
        self.0.push_str("}\n");
    }

    /// Adds a rule that yields to anything the site says.
    pub(super) fn default_rule(&mut self, selector: &str, property: &str, value: &str) {
        // Writing to a string cannot fail.
        let _ = writeln!(self.0, ":where({selector}){{{property}:{value}}}");
    }

    /// Adds the style sheet of the user as it is, except for what would break out of it.
    pub(super) fn user_css(&mut self, css: &str) {
        if css.trim().is_empty() {
            return;
        }
        let css = without_closing_tag(css, "style");
        self.0.push_str(&css);
        self.0.push_str(&closing(&css));
        self.0.push('\n');
    }

    pub(super) fn finish(self) -> String {
        self.0
    }
}

/// A number as CSS wants it, without needless decimals.
pub(super) fn number(value: f32) -> String {
    let text = format!("{value:.3}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text == "-0" { "0" } else { text }.into()
}

/// Escapes the slash of `</style` or `</script`. In CSS as in JavaScript this changes nothing
/// inside a string, the only place where these letters can mean something.
pub(super) fn without_closing_tag(text: &str, tag: &str) -> String {
    let mut result = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(position) = rest.find("</") {
        let (before, after) = rest.split_at(position + 1);
        result.push_str(before);
        let name = after.get(1..=tag.len());
        if name.is_some_and(|name| name.eq_ignore_ascii_case(tag)) {
            result.push('\\');
        }
        rest = after;
    }
    result.push_str(rest);
    result
}

/// What is missing at the end of a style sheet for the next one to be read correctly: the
/// closing of a comment, a string and blocks. Browsers do the same at the end of a file.
fn closing(css: &str) -> String {
    let mut blocks = Vec::new();
    let mut string = None;
    let mut dangling_escape = "";
    let mut chars = css.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\' {
            if chars.next().is_none() {
                // Without this, the escape would apply to whatever is added after it.
                dangling_escape = "\n";
            }
        } else if let Some(mark) = string {
            // A line break ends a string, even an unfinished one.
            if c == mark || c == '\n' {
                string = None;
            }
        } else if c == '/' && chars.peek() == Some(&'*') {
            chars.next();
            if !skip_comment(&mut chars) {
                return format!("*/{}", closers(&blocks));
            }
        } else if matches!(c, '"' | '\'') {
            string = Some(c);
        } else {
            track_block(&mut blocks, c);
        }
    }
    let mark = string.map(String::from).unwrap_or_default();
    format!("{dangling_escape}{mark}{}", closers(&blocks))
}

/// Keeps the closing characters still expected.
fn track_block(blocks: &mut Vec<char>, c: char) {
    match c {
        '{' => blocks.push('}'),
        '(' => blocks.push(')'),
        '[' => blocks.push(']'),
        _ if blocks.last() == Some(&c) => {
            blocks.pop();
        }
        _ => {}
    }
}

/// Returns whether the comment ends.
fn skip_comment(chars: &mut impl Iterator<Item = char>) -> bool {
    let mut previous = ' ';
    for c in chars {
        if previous == '*' && c == '/' {
            return true;
        }
        previous = c;
    }
    false
}

fn closers(blocks: &[char]) -> String {
    blocks.iter().rev().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn embedded(css: &str) -> String {
        let mut sheet = Sheet::default();
        sheet.user_css(css);
        sheet.finish()
    }

    #[test]
    fn numbers_are_written_without_noise() {
        for (value, text) in [
            (1.0, "1"),
            (0.5, "0.5"),
            (1.0 / 3.0, "0.333"),
            (-0.000_01, "0"),
        ] {
            assert_eq!(number(value), text);
        }
    }

    #[test]
    fn a_well_formed_style_sheet_is_left_as_it_is() {
        let css = "/* it's */ a[title=\"}\"]:hover { color: red } @media print { b { top: 0 } }";
        assert_eq!(embedded(css), format!("{css}\n"));
    }

    #[test]
    fn an_unfinished_style_sheet_does_not_swallow_the_next_one() {
        for (css, closed) in [
            ("a { color: red", "a { color: red}\n"),
            ("@media print { a {", "@media print { a {}}\n"),
            ("a { /* later", "a { /* later*/}\n"),
            ("a { content: \"x", "a { content: \"x\"}\n"),
            ("a { background: url(x", "a { background: url(x)}\n"),
            ("a { color: red\\", "a { color: red\\\n}\n"),
            ("a { content: 'x\\", "a { content: 'x\\\n'}\n"),
        ] {
            assert_eq!(embedded(css), closed);
        }
    }

    #[test]
    fn a_style_sheet_cannot_close_the_element_that_holds_it() {
        let css = embedded("a::after { content: '</STYLE><script>' }");
        assert_eq!(css, "a::after { content: '<\\/STYLE><script>' }\n");
    }

    #[test]
    fn other_closing_tags_are_left_alone() {
        assert_eq!(without_closing_tag("</b></", "style"), "</b></");
    }

    proptest! {
        #[test]
        fn no_text_can_close_the_element(text in "(<|/|</|style|STYLE|é| ){0,12}") {
            let safe = without_closing_tag(&text, "style").to_lowercase();
            prop_assert!(!safe.contains("</style"));
        }

        #[test]
        fn a_closed_style_sheet_needs_no_more_closing(css in r#"[a{}()"'*/\\ \n]{0,20}"#) {
            let closed = format!("{css}{}", closing(&css));
            prop_assert_eq!(closing(&closed), "");
        }
    }
}
