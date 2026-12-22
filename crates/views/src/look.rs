//! From the palette of a space to the colours of the toolkit.

use solstice_domain::theme::{Palette, Rgb, Tint};
use solstice_ui::controls::{Colors, Tokens};
use solstice_ui::prelude::{Color, linear_gradient};
use solstice_ui::scene::Fill;
use std::hash::{DefaultHasher, Hash as _, Hasher as _};

/// How a window is painted.
#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    pub palette: Palette,
    pub tokens: Tokens,
}

impl Look {
    pub fn new(palette: Palette) -> Self {
        let dark = palette.scheme == solstice_domain::theme::Scheme::Dark;
        let (scrim, shadow) = if dark { (0.5, 0.5) } else { (0.24, 0.18) };
        let tokens = Tokens::new(Colors {
            text: opaque(palette.text.primary),
            text_muted: opaque(palette.text.secondary),
            text_disabled: opaque(palette.text.disabled),
            surface: tint(palette.surface),
            hover: tint(palette.hover),
            pressed: tint(palette.pressed),
            selected: tint(palette.selected),
            separator: tint(palette.separator),
            panel: opaque(palette.panel),
            accent: opaque(palette.accent),
            on_accent: opaque(palette.on_accent),
            info: opaque(palette.signals.info),
            success: opaque(palette.signals.success),
            warning: opaque(palette.signals.warning),
            danger: opaque(palette.signals.danger),
            scrim: Color::BLACK.alpha(scrim),
            shadow: Color::BLACK.alpha(shadow),
        });
        Self { palette, tokens }
    }

    /// The tokens for controls on a panel. What is set into the sky would not show there.
    pub fn on_panel(&self) -> Tokens {
        let mut tokens = self.tokens;
        tokens.colors.surface = tokens.colors.hover;
        tokens
    }

    /// A number that changes with the light: every colour of the window comes from these.
    pub(crate) fn mood(&self) -> u64 {
        let palette = &self.palette;
        let mut hasher = DefaultHasher::new();
        (
            palette.sky.stops,
            palette.text.primary,
            palette.text.secondary,
        )
            .hash(&mut hasher);
        (palette.accent, palette.panel, palette.selected.color).hash(&mut hasher);
        hasher.finish()
    }

    /// The gradient behind everything.
    pub fn sky(&self) -> Fill {
        let [start, middle, end] = self.palette.sky.stops;
        linear_gradient(
            self.palette.sky.angle,
            [
                (0.0, opaque(start)),
                (0.5, opaque(middle)),
                (1.0, opaque(end)),
            ],
        )
    }
}

pub(crate) fn opaque(color: Rgb) -> Color {
    Color::from_bytes(color.r, color.g, color.b)
}

pub(crate) fn tint(tint: Tint) -> Color {
    opaque(tint.color).alpha(tint.alpha)
}
