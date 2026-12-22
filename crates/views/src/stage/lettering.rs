//! Words in the sizes of the design.

use crate::Element;
use solstice_ui::controls::{Tokens, TypeStyle};
use solstice_ui::prelude::*;
use std::borrow::Cow;

type Written = Cow<'static, str>;

pub(crate) fn written(words: impl Into<Written>, style: TypeStyle, color: Color) -> Element {
    text(words)
        .font(style.size, style.line_height)
        .weight(style.weight)
        .color(color)
}

/// The title of a panel or of a question.
pub(crate) fn title(tokens: &Tokens, words: impl Into<Written>) -> Element {
    written(words, tokens.fonts.title, tokens.colors.text)
}

pub(crate) fn body(tokens: &Tokens, words: impl Into<Written>) -> Element {
    written(words, tokens.fonts.body, tokens.colors.text)
}

/// What explains the rest.
pub(crate) fn muted(tokens: &Tokens, words: impl Into<Written>) -> Element {
    written(words, tokens.fonts.body, tokens.colors.text_muted)
}

/// The heading of a group.
pub(crate) fn label(tokens: &Tokens, words: impl Into<Written>) -> Element {
    written(words, tokens.fonts.label, tokens.colors.text_muted)
}

/// An address or a code, to be read letter by letter.
pub(crate) fn code(tokens: &Tokens, words: impl Into<Written>) -> Element {
    text(words)
        .mono()
        .font(11.5, 16.0)
        .color(tokens.colors.text_muted)
}
