//! Finding where an address stops.

/// Longer targets are not addresses.
const MAX_TARGET: usize = 2_048;

/// Reads `(address)` or `(address "title")`: the address and the length of the whole.
pub(super) fn target(text: &str) -> Option<(&str, usize)> {
    let inside = text.strip_prefix('(')?;
    let mut depth = 0_usize;
    let end = inside
        .char_indices()
        .take_while(|(index, _)| *index <= MAX_TARGET)
        .find(|(_, c)| {
            match c {
                '(' => depth += 1,
                ')' if depth == 0 => return true,
                ')' => depth -= 1,
                _ => {}
            }
            c.is_whitespace()
        })
        .map(|(index, _)| index)
        .filter(|end| *end > 0)?;
    let (address, after) = inside.split_at(end);
    let after = match after.trim_start_matches(' ').strip_prefix('"') {
        Some(title) => title.split_once('"')?.1,
        None => after,
    };
    let closed = after.strip_prefix(')')?;
    Some((address, text.len() - closed.len()))
}

/// The length of the web address `text` starts with, if any.
pub(super) fn address_length(text: &str) -> Option<usize> {
    let host = text
        .strip_prefix("https://")
        .or_else(|| text.strip_prefix("http://"))?;
    let end = text
        .find(|c: char| c.is_whitespace() || matches!(c, '<' | '>' | '"' | '`'))
        .unwrap_or(text.len());
    host.starts_with(|c: char| c.is_alphanumeric() || c == '[')
        .then_some(end)
}

/// The full stop after an address belongs to the sentence, and so does a bracket it did not open.
pub(super) fn without_sentence_marks(mut address: &str) -> &str {
    let opened = address.matches('(').count();
    let mut closed = address.matches(')').count();
    while let Some(last) = address.chars().next_back() {
        match last {
            ')' if closed > opened => closed -= 1,
            '.' | ',' | ';' | ':' | '!' | '?' | '\'' | '*' | '_' | ']' => {}
            _ => break,
        }
        address = &address[..address.len() - last.len_utf8()];
    }
    address
}
