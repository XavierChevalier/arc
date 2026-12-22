//! Just enough HTML to read a few tags out of pages and bookmark files nobody validated.
//!
//! Not a parser: a scanner that yields tags and text in order, in one pass, whatever the input.

mod entities;

pub(crate) use entities::{decode_entities, escape};

/// A piece of a document, borrowed from it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Token<'a> {
    Open(Tag<'a>),
    /// The name of the closing tag.
    Close(&'a str),
    /// As written: entities are not decoded.
    Text(&'a str),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Tag<'a> {
    pub(crate) name: &'a str,
    attributes: &'a str,
}

impl Tag<'_> {
    pub(crate) fn is(&self, name: &str) -> bool {
        self.name.eq_ignore_ascii_case(name)
    }

    /// The decoded value of the first attribute with this name. Empty for a bare attribute.
    pub(crate) fn attribute(&self, name: &str) -> Option<String> {
        let mut rest = self.attributes;
        loop {
            let (key, value, after) = split_attribute(rest)?;
            if key.eq_ignore_ascii_case(name) {
                return Some(decode_entities(value));
            }
            rest = after;
        }
    }
}

/// Splits the first attribute off: its name, its value, and what follows.
fn split_attribute(text: &str) -> Option<(&str, &str, &str)> {
    let text = text.trim_start_matches(|c: char| c.is_ascii_whitespace() || c == '/');
    if text.is_empty() {
        return None;
    }
    // A stray `=` at the start belongs to the name, as in browsers. It keeps the scan moving.
    let first = text.chars().next().map_or(0, char::len_utf8);
    let end = text[first..]
        .find(|c: char| c.is_ascii_whitespace() || matches!(c, '=' | '/'))
        .map_or(text.len(), |position| first + position);
    let (key, rest) = text.split_at(end);
    let Some(value) = rest.trim_start().strip_prefix('=').map(str::trim_start) else {
        return Some((key, "", rest));
    };
    for quote in ['"', '\''] {
        if let Some(quoted) = value.strip_prefix(quote) {
            let (value, rest) = quoted.split_once(quote).unwrap_or((quoted, ""));
            return Some((key, value, rest));
        }
    }
    let end = value
        .find(|c: char| c.is_ascii_whitespace())
        .unwrap_or(value.len());
    Some((key, &value[..end], &value[end..]))
}

/// Scans a document from start to end.
pub(crate) fn tokens(html: &str) -> Tokens<'_> {
    Tokens {
        rest: html,
        raw: None,
        ignore_quotes: false,
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Tokens<'a> {
    rest: &'a str,
    /// Inside an element whose content is not markup, until its closing tag.
    raw: Option<&'a str>,
    /// Set once a quote turned out never to close. Without it, a hostile document could have
    /// every tag scan the rest of the document in vain.
    ignore_quotes: bool,
}

impl<'a> Iterator for Tokens<'a> {
    type Item = Token<'a>;

    fn next(&mut self) -> Option<Token<'a>> {
        if let Some(element) = self.raw.take() {
            let end = find_closing(self.rest, element);
            let text = self.take(end);
            if !text.is_empty() {
                return Some(Token::Text(text));
            }
        }
        loop {
            if self.rest.is_empty() {
                return None;
            }
            if self.rest.starts_with("<!") || self.rest.starts_with("<?") {
                let end = declaration_len(self.rest);
                self.take(end);
                continue;
            }
            return Some(match self.tag() {
                Some(tag) => tag,
                None => Token::Text(self.text()),
            });
        }
    }
}

impl<'a> Tokens<'a> {
    fn take(&mut self, length: usize) -> &'a str {
        let (taken, rest) = self.rest.split_at(length);
        self.rest = rest;
        taken
    }

    /// Up to the next thing that could be markup. At least one character, so the scan advances.
    fn text(&mut self) -> &'a str {
        let first = self.rest.chars().next().map_or(0, char::len_utf8);
        let end = self.rest[first..]
            .find('<')
            .map_or(self.rest.len(), |position| first + position);
        self.take(end)
    }

    fn tag(&mut self) -> Option<Token<'a>> {
        let inside = self.rest.strip_prefix('<')?;
        let (closing, inside) = match inside.strip_prefix('/') {
            Some(inside) => (true, inside),
            None => (false, inside),
        };
        if !inside.starts_with(|c: char| c.is_ascii_alphabetic()) {
            return None;
        }
        let quoted = if self.ignore_quotes {
            None
        } else {
            tag_len(inside)
        };
        let Some(length) = quoted.or_else(|| inside.find('>')) else {
            // No tag can end any more: what is left is one text.
            return Some(Token::Text(self.take(self.rest.len())));
        };
        self.ignore_quotes |= quoted.is_none();
        let content = &inside[..length];
        let name_end = content
            .find(|c: char| c.is_ascii_whitespace() || c == '/')
            .unwrap_or(length);
        let (name, attributes) = content.split_at(name_end);
        // Past the `>`.
        self.rest = &inside[length + 1..];
        if closing {
            return Some(Token::Close(name));
        }
        if ["script", "style"].contains(&name.to_ascii_lowercase().as_str()) {
            self.raw = Some(name);
        }
        Some(Token::Open(Tag { name, attributes }))
    }
}

/// Where the tag ends, given that a `>` between quotes does not count. `None` when it never does.
fn tag_len(inside: &str) -> Option<usize> {
    let mut quote = None;
    // A quote only starts a value after an equal sign; elsewhere it is a typing error.
    let mut after_equal = false;
    for (position, byte) in inside.bytes().enumerate() {
        match quote {
            Some(mark) => {
                if byte == mark {
                    quote = None;
                }
            }
            None if byte == b'>' => return Some(position),
            None if after_equal && matches!(byte, b'"' | b'\'') => quote = Some(byte),
            None => {}
        }
        after_equal = byte == b'=' || (after_equal && byte.is_ascii_whitespace());
    }
    None
}

fn declaration_len(text: &str) -> usize {
    let end = if text.starts_with("<!--") { "-->" } else { ">" };
    text.find(end)
        .map_or(text.len(), |position| position + end.len())
}

fn find_closing(text: &str, element: &str) -> usize {
    let mut from = 0;
    while let Some(position) = text[from..].find("</") {
        let start = from + position;
        let name = text.get(start + 2..start + 2 + element.len());
        if name.is_some_and(|name| name.eq_ignore_ascii_case(element)) {
            return start;
        }
        from = start + 2;
    }
    text.len()
}

/// One line without control characters, with single spaces.
pub(crate) fn one_line(text: &str) -> String {
    let mut result = String::with_capacity(text.len());
    for word in text.split(|c: char| c.is_whitespace() || c.is_control()) {
        if !word.is_empty() {
            if !result.is_empty() {
                result.push(' ');
            }
            result.push_str(word);
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn read(html: &str) -> String {
        tokens(html)
            .map(|token| match token {
                Token::Open(tag) => format!("<{}>", tag.name),
                Token::Close(name) => format!("</{name}>"),
                Token::Text(text) => format!("[{text}]"),
            })
            .collect()
    }

    fn attribute(html: &str, name: &str) -> Option<String> {
        tokens(html).find_map(|token| match token {
            Token::Open(tag) => tag.attribute(name),
            _ => None,
        })
    }

    #[test]
    fn tags_and_text_come_in_order() {
        assert_eq!(read("<p>a <B>b</B></p>"), "<p>[a ]<B>[b]</B></p>");
    }

    #[test]
    fn comments_and_declarations_are_skipped() {
        assert_eq!(read("<!DOCTYPE html><!-- <a> > --><?x?>b"), "[b]");
        assert_eq!(read("a<!-- never closed"), "[a]");
    }

    #[test]
    fn a_lone_angle_bracket_is_text() {
        assert_eq!(read("1 < 2"), "[1 ][< 2]");
        assert_eq!(read("a <b"), "[a ][<b]");
    }

    #[test]
    fn a_quote_never_closed_does_not_swallow_the_document() {
        assert_eq!(read("<a x=\">b<i y='>c"), "<a>[b]<i>[c]");
        assert_eq!(read("<a \"x>b<i>"), "<a>[b]<i>", "it is not even a value");
    }

    #[test]
    fn a_hostile_document_does_not_take_forever() {
        for piece in ["<b ", "<a x=\">\"", "<a x='", "</", "<!", "&#"] {
            let html = piece.repeat(200_000);
            assert!(tokens(&html).count() <= html.len(), "{piece}");
        }
    }

    #[test]
    fn the_content_of_a_script_is_not_markup() {
        let html = "<script>if (a<b) '<p>'</SCRIPT><p>";
        assert_eq!(read(html), "<script>[if (a<b) '<p>']</SCRIPT><p>");
        assert_eq!(read("<style></style>"), "<style></style>");
        let html = "<script>a = '</b>'</script>c";
        assert_eq!(read(html), "<script>[a = '</b>']</script>[c]");
    }

    #[test]
    fn attributes_are_read_however_they_are_quoted() {
        let html = r#"<a one="1 > 0" two='2' THREE=3 four five = "a&amp;b"/>"#;
        for (name, value) in [
            ("one", "1 > 0"),
            ("two", "2"),
            ("three", "3"),
            ("four", ""),
            ("five", "a&b"),
        ] {
            assert_eq!(attribute(html, name).as_deref(), Some(value), "{name}");
        }
        assert_eq!(attribute(html, "six"), None);
    }

    #[test]
    fn a_text_on_one_line_has_single_spaces() {
        assert_eq!(one_line(" a\n\t b\u{0}c\u{a0} "), "a b c");
    }

    proptest! {
        #[test]
        fn any_text_is_scanned_to_its_end(html in "([<>/!=\"'& a-c-]|<a |</|<!--|script|é){0,40}") {
            for token in tokens(&html) {
                if let Token::Open(tag) = token {
                    let _ = tag.attribute("c");
                }
            }
        }

        #[test]
        fn an_escaped_attribute_is_read_back(text in any::<String>()) {
            let quoted = format!("<a title=\"{}\">", escape(&text));
            prop_assert_eq!(attribute(&quoted, "title"), Some(text));
        }
    }
}
