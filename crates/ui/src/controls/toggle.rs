use super::Tokens;
use crate::element::{Element, Presence, icon, row, text};
use crate::motion;
use crate::scene::Color;
use crate::style::{LayoutStyle, PaintStyle, TextStyle};
use accesskit::Role;
use std::borrow::Cow;

const TRACK: [f32; 2] = [36.0, 20.0];
const THUMB: f32 = 12.0;

/// Something that is on or off, at once. The label is only told: put the words next to it.
pub fn switch<M>(
    tokens: &Tokens,
    label: impl Into<Cow<'static, str>>,
    on: bool,
    toggle: M,
) -> Element<M> {
    let colors = tokens.colors;
    let [width, height] = TRACK;
    let inset = (height - THUMB) / 2.0;
    let (fill, thumb) = if on {
        (colors.accent, colors.on_accent)
    } else {
        (colors.surface, colors.text_muted)
    };
    let place = if on { width - THUMB - inset } else { inset };
    let outline = if on {
        Color::TRANSPARENT
    } else {
        colors.text_muted
    };
    let thumb = row()
        .square(THUMB)
        .radius(THUMB / 2.0)
        .margin_left(place)
        .shrink(0.0)
        .fill(thumb)
        .transition(motion::ROWS);
    row()
        .role(Role::Switch)
        .label(label)
        .checked(on)
        .size(width, height)
        .shrink(0.0)
        .radius(height / 2.0)
        .fill(fill)
        .border(1.5, outline)
        .transition(motion::TOUCH)
        .when_pressed(|s| s.scale(0.95))
        .when_disabled(|s| s.opacity(0.45))
        .when_focus_visible(|s| s.border(tokens.shapes.focus_ring, focus_color(tokens, on)))
        .on_click(toggle)
        .child(thumb)
}

/// The accent, or what shows on the accent.
fn focus_color(tokens: &Tokens, on: bool) -> Color {
    if on {
        tokens.colors.text
    } else {
        tokens.colors.accent
    }
}

/// A box to tick, followed by its words.
pub fn checkbox<M>(
    tokens: &Tokens,
    label: impl Into<Cow<'static, str>>,
    checked: bool,
    toggle: M,
) -> Element<M> {
    const SIDE: f32 = 16.0;
    let colors = tokens.colors;
    let tick = || {
        icon("check")
            .key("tick")
            .square(SIDE - 2.0)
            .color(colors.on_accent)
            .decorative()
            .presence(Presence::fade().scale(0.4), motion::ROWS)
    };
    let (fill, outline) = if checked {
        (colors.accent, Color::TRANSPARENT)
    } else {
        (colors.surface, colors.text_muted)
    };
    let mark = row()
        .square(SIDE)
        .shrink(0.0)
        .centered()
        .radius(5.0)
        .fill(fill)
        .border(1.5, outline)
        .transition(motion::TOUCH)
        .children(checked.then(tick));
    row()
        .role(Role::CheckBox)
        .checked(checked)
        .gap(8.0)
        .padding_x(6.0)
        .padding_y(4.0)
        .margin_left(-6.0)
        .radius(tokens.shapes.control_radius)
        .typeset(tokens.fonts.body, colors.text)
        .when_disabled(|s| s.opacity(0.45))
        .focus_ring(tokens)
        .on_click(toggle)
        .child(mark)
        .child(text(label))
}
