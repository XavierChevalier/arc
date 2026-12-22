use super::Tokens;
use super::tokens::{away, over};
use crate::element::{Element, icon, row, text};
use crate::motion;
use crate::scene::{Color, Shadow};
use crate::style::{LayoutStyle, PaintStyle, TextStyle};
use accesskit::Role;
use std::borrow::Cow;

/// How much a button calls for attention.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ButtonLook {
    /// The one thing to do here.
    Primary,
    #[default]
    Plain,
    /// Only words, until the pointer comes.
    Quiet,
    /// Destroys something.
    Danger,
}

struct Fills {
    rest: Color,
    hovered: Color,
    pressed: Color,
    words: Color,
}

impl Fills {
    fn of(look: ButtonLook, tokens: &Tokens) -> Self {
        let colors = &tokens.colors;
        let solid = |fill: Color, words: Color| Self {
            rest: fill,
            hovered: away(fill, words, 0.1),
            pressed: away(fill, words, 0.2),
            words,
        };
        match look {
            ButtonLook::Primary => solid(colors.accent, colors.on_accent),
            ButtonLook::Danger => solid(colors.danger, colors.panel),
            ButtonLook::Plain => Self {
                rest: colors.surface,
                hovered: over(colors.hover, colors.surface),
                pressed: over(colors.pressed, colors.surface),
                words: colors.text,
            },
            ButtonLook::Quiet => Self {
                rest: Color::TRANSPARENT,
                hovered: colors.hover,
                pressed: colors.pressed,
                words: colors.text,
            },
        }
    }
}

/// A button that says what it does. Give it a message with [`Element::on_click`].
pub fn button<M>(
    tokens: &Tokens,
    look: ButtonLook,
    label: impl Into<Cow<'static, str>>,
) -> Element<M> {
    base(tokens, look)
        .padding_x(14.0)
        .child(text(label).weight(500).single_line())
}

/// Puts an icon before the words of a button.
pub fn with_icon<M>(tokens: &Tokens, mut button: Element<M>, name: &'static str) -> Element<M> {
    button.children.insert(0, picto(tokens, name));
    button.padding_left(10.0)
}

/// A button that only shows an icon. The label is its name and its tooltip.
pub fn icon_button<M>(
    tokens: &Tokens,
    name: &'static str,
    label: impl Into<Cow<'static, str>>,
) -> Element<M> {
    let label = label.into();
    base(tokens, ButtonLook::Quiet)
        .width(tokens.shapes.control_height)
        .label(label.clone())
        .tooltip(label)
        .child(picto(tokens, name))
}

pub(super) fn picto<M>(tokens: &Tokens, name: &'static str) -> Element<M> {
    icon(name)
        .square(tokens.shapes.icon)
        .shrink(0.0)
        .decorative()
}

fn base<M>(tokens: &Tokens, look: ButtonLook) -> Element<M> {
    let fills = Fills::of(look, tokens);
    let colors = tokens.colors;
    let halo = Shadow {
        color: colors.accent.alpha(0.45),
        blur: 0.0,
        spread: tokens.shapes.focus_ring + 1.0,
        offset: [0.0; 2],
    };
    let solid = matches!(look, ButtonLook::Primary | ButtonLook::Danger);
    let button = row()
        .role(Role::Button)
        .height(tokens.shapes.control_height)
        .shrink(0.0)
        .centered()
        .gap(6.0)
        .radius(tokens.shapes.control_radius)
        .typeset(tokens.fonts.body, fills.words)
        .fill(fills.rest)
        .transition(motion::TOUCH)
        .when_hovered(|s| s.fill(fills.hovered))
        .when_open(|s| s.fill(fills.pressed))
        .when_pressed(|s| s.fill(fills.pressed).scale(0.97))
        .when_disabled(|s| {
            let fill = if look == ButtonLook::Quiet {
                Color::TRANSPARENT
            } else {
                colors.surface
            };
            s.fill(fill).color(colors.text_disabled)
        });
    if solid {
        // A ring of the accent would not show on the accent.
        button.when_focus_visible(|s| s.shadow(halo))
    } else {
        button.focus_ring(tokens)
    }
}
