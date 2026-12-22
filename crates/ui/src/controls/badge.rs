use super::Tokens;
use crate::element::{Element, row, text};
use crate::scene::Color;
use crate::style::{LayoutStyle, PaintStyle, TextStyle};
use std::borrow::Cow;

/// What a piece of information is about.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tone {
    #[default]
    Neutral,
    Accent,
    Info,
    Success,
    Warning,
    Danger,
}

impl Tone {
    /// Readable on a panel.
    pub(super) fn color(self, tokens: &Tokens) -> Color {
        let colors = &tokens.colors;
        match self {
            Self::Neutral => colors.text_muted,
            Self::Accent => colors.accent,
            Self::Info => colors.info,
            Self::Success => colors.success,
            Self::Warning => colors.warning,
            Self::Danger => colors.danger,
        }
    }
}

/// A count or a word in a coloured pill.
pub fn badge<M>(tokens: &Tokens, tone: Tone, words: impl Into<Cow<'static, str>>) -> Element<M> {
    const HEIGHT: f32 = 18.0;
    let colors = tokens.colors;
    let (fill, ink) = match tone {
        Tone::Neutral => (colors.surface, colors.text_muted),
        Tone::Accent => (colors.accent, colors.on_accent),
        // A signal is readable on the panel, therefore the panel is readable on the signal.
        _ => (tone.color(tokens), colors.panel),
    };
    row()
        .height(HEIGHT)
        .min_width(HEIGHT)
        .shrink(0.0)
        .centered()
        .padding_x(6.0)
        .radius(HEIGHT / 2.0)
        .fill(fill)
        .typeset(tokens.fonts.label, ink)
        .child(text(words).single_line())
}

/// The keys of a shortcut, already spelled for the system in use.
pub fn shortcut_hint<M>(tokens: &Tokens, keys: impl Into<Cow<'static, str>>) -> Element<M> {
    row()
        .shrink(0.0)
        .centered()
        .padding_x(5.0)
        .padding_y(1.0)
        .radius(tokens.shapes.control_radius / 2.0)
        .border(1.0, tokens.colors.separator)
        .typeset(tokens.fonts.label, tokens.colors.text_muted)
        .child(text(keys).single_line().weight(500))
}
