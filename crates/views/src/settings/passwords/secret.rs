//! A password that the user asked to see.

use crate::Element;
use solstice_application::ports::engine::Secret;
use solstice_ui::Highlight;
use solstice_ui::controls::Tokens;
use solstice_ui::prelude::*;
use std::ops::Range;

/// Digits and signs have their own colours: a password read aloud, or copied by hand onto another
/// device, has no other clue.
pub(super) fn characters(tokens: &Tokens, password: &Secret) -> Element {
    let password = password.reveal();
    let colors = tokens.colors;
    let tint = |color: Color| Highlight {
        color: Some(color),
        weight: None,
        background: None,
    };
    let digits = places(password, char::is_numeric);
    let signs = places(password, |c| !c.is_alphanumeric());
    text(password.to_owned())
        .confidential()
        .mono()
        .font(15.0, 24.0)
        .weight(500)
        .color(colors.text)
        .highlight(digits, tint(colors.accent))
        .highlight(signs, tint(colors.info))
}

fn places(text: &str, wanted: impl Fn(char) -> bool) -> Vec<Range<usize>> {
    text.char_indices()
        .filter(|(_, c)| wanted(*c))
        .map(|(start, c)| start..start + c.len_utf8())
        .collect()
}
