use super::Tokens;
use super::badge::Tone;
use super::button::picto;
use super::surface::panel;
use crate::element::{Element, Presence, column, text};
use crate::motion;
use crate::style::{Align, Direction, Justify, LayoutStyle, PaintStyle, TextStyle};
use accesskit::Role;
use std::borrow::Cow;

/// Above everything but menus.
const LAYER: i16 = 950;

/// A short message about something that has just happened. Give it a key, its buttons with
/// [`Element::child`], and a way to go with [`Element::expires_after`].
pub fn toast<M>(tokens: &Tokens, tone: Tone, words: impl Into<Cow<'static, str>>) -> Element<M> {
    let name = match tone {
        Tone::Neutral => None,
        Tone::Accent => Some("sparkle"),
        Tone::Info => Some("info"),
        Tone::Success => Some("check"),
        Tone::Warning | Tone::Danger => Some("warning"),
    };
    let role = if tone == Tone::Danger {
        Role::Alert
    } else {
        Role::Status
    };
    let below = Presence::fade().scale(0.94).slide(0.0, 14.0);
    let words = words.into();
    panel(tokens)
        .direction(Direction::Row)
        .align(Align::Center)
        .role(role)
        .label(words.clone())
        .live()
        .min_height(tokens.shapes.row_height + 6.0)
        .max_width(420.0)
        .shrink(0.0)
        .gap(8.0)
        .padding_x(12.0)
        .padding_y(5.0)
        .presence(below, motion::PANELS)
        .glide(motion::ROWS)
        .children(name.map(|name| picto(tokens, name).color(tone.color(tokens))))
        .child(
            text(words)
                .grow(1.0)
                .min_width(0.0)
                .max_lines(3)
                .decorative(),
        )
}

/// Where the messages show: one above the other at the bottom of the window, the last one lowest.
/// What is between them stays reachable. To add to the element that fills the window.
pub fn toasts<M>(messages: impl IntoIterator<Item = Element<M>>) -> Element<M> {
    column()
        .absolute()
        .inset(0.0)
        .layer(LAYER)
        .padding(16.0)
        .gap(8.0)
        .align(Align::Center)
        .justify(Justify::End)
        .children(messages)
}
