use crate::element::Element;
use crate::scene::Color;
use crate::style::{PaintStyle, TextStyle};

/// The look of the controls, chosen by the application for each space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tokens {
    pub colors: Colors,
    pub shapes: Shapes,
    pub fonts: Fonts,
}

impl Tokens {
    /// These colours, with the usual shapes and fonts.
    pub fn new(colors: Colors) -> Self {
        Self {
            colors,
            shapes: Shapes::default(),
            fonts: Fonts::default(),
        }
    }
}

/// Text must be readable on every other colour here; that is up to whoever chooses them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Colors {
    pub text: Color,
    pub text_muted: Color,
    pub text_disabled: Color,
    /// Fields and groups set into the background.
    pub surface: Color,
    /// Laid over the background under the pointer, then under a pressed button.
    pub hover: Color,
    pub pressed: Color,
    /// The raised surface of what is chosen.
    pub selected: Color,
    pub separator: Color,
    /// Opaque background of what floats: menus, dialogs, messages. Also the text on a control
    /// filled with one of the signals below.
    pub panel: Color,
    pub accent: Color,
    pub on_accent: Color,
    pub info: Color,
    pub success: Color,
    pub warning: Color,
    pub danger: Color,
    /// Laid over the window behind a dialog.
    pub scrim: Color,
    pub shadow: Color,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shapes {
    pub control_height: f32,
    pub control_radius: f32,
    pub row_height: f32,
    pub panel_radius: f32,
    /// Side of the icon of a control.
    pub icon: f32,
    /// Width of the ring around what has the focus.
    pub focus_ring: f32,
}

impl Default for Shapes {
    fn default() -> Self {
        Self {
            control_height: 30.0,
            control_radius: 8.0,
            row_height: 34.0,
            panel_radius: 12.0,
            icon: 18.0,
            focus_ring: 2.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TypeStyle {
    pub size: f32,
    pub line_height: f32,
    pub weight: u16,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fonts {
    pub body: TypeStyle,
    /// Titles of dialogs.
    pub title: TypeStyle,
    /// Badges, hints and headings of groups.
    pub label: TypeStyle,
}

impl Default for Fonts {
    fn default() -> Self {
        let style = |size, line_height, weight| TypeStyle {
            size,
            line_height,
            weight,
        };
        Self {
            body: style(13.0, 18.0, 400),
            title: style(15.0, 22.0, 600),
            label: style(11.0, 14.0, 600),
        }
    }
}

impl<M> Element<M> {
    pub(super) fn typeset(self, style: TypeStyle, color: Color) -> Self {
        self.font(style.size, style.line_height)
            .weight(style.weight)
            .color(color)
    }

    /// A ring drawn inside the edge when the keyboard brings the focus here.
    pub(super) fn focus_ring(self, tokens: &Tokens) -> Self {
        let (width, color) = (tokens.shapes.focus_ring, tokens.colors.accent);
        self.when_focus_visible(|s| s.border(width, color))
    }
}

/// A translucent colour laid over another one.
pub(super) fn over(top: Color, below: Color) -> Color {
    let rest = below.a * (1.0 - top.a);
    let alpha = top.a + rest;
    if alpha <= 0.0 {
        return Color::TRANSPARENT;
    }
    let blend = |top_part: f32, below_part: f32| (top_part * top.a + below_part * rest) / alpha;
    Color {
        r: blend(top.r, below.r),
        g: blend(top.g, below.g),
        b: blend(top.b, below.b),
        a: alpha,
    }
}

/// A fill a little further from the words on it, so that they stay readable.
pub(super) fn away(fill: Color, words: Color, share: f32) -> Color {
    let light = |color: Color| color.r + color.g + color.b;
    let opposite = if light(words) > light(fill) {
        Color::BLACK
    } else {
        Color::WHITE
    };
    fill.mix(opposite.alpha(fill.a), share)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_opaque_colour_hides_what_is_below() {
        assert_eq!(over(Color::WHITE, Color::BLACK), Color::WHITE);
        assert_eq!(over(Color::TRANSPARENT, Color::BLACK), Color::BLACK);
        assert_eq!(
            over(Color::TRANSPARENT, Color::TRANSPARENT),
            Color::TRANSPARENT
        );
    }

    #[test]
    fn two_veils_are_denser_than_one() {
        let veil = Color::BLACK.alpha(0.5);
        assert!((over(veil, veil).a - 0.75).abs() < 1e-6);
    }

    #[test]
    fn a_fill_moves_away_from_its_words() {
        let grey = Color::WHITE.mix(Color::BLACK, 0.5);
        assert!(away(grey, Color::WHITE, 0.2).r < grey.r);
        assert!(away(grey, Color::BLACK, 0.2).r > grey.r);
    }
}
