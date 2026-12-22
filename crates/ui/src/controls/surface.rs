use super::Tokens;
use crate::element::{Element, Presence, column, row, text};
use crate::motion;
use crate::scene::Shadow;
use crate::style::{LayoutStyle, PaintStyle, percent};
use std::borrow::Cow;

/// The background of what floats over the rest.
pub fn panel<M>(tokens: &Tokens) -> Element<M> {
    let colors = tokens.colors;
    column()
        .fill(colors.panel)
        .radius(tokens.shapes.panel_radius)
        .border(1.0, colors.separator)
        .shadow(Shadow {
            color: colors.shadow,
            blur: 24.0,
            spread: 0.0,
            offset: [0.0, 8.0],
        })
        .typeset(tokens.fonts.body, colors.text)
}

/// Content for [`Element::popup`]: unfolds from what opened it.
pub fn popover<M>(tokens: &Tokens) -> Element<M> {
    unfolding(panel(tokens)).padding(12.0).gap(8.0)
}

pub(super) fn unfolding<M>(surface: Element<M>) -> Element<M> {
    let folded = Presence::fade().scale(0.96).slide(0.0, -4.0);
    surface
        .transform_origin(0.0, 0.0)
        .enter(folded, motion::PANELS)
        .exit(Presence::fade(), motion::FADE)
}

/// A look for [`Ui::set_tooltip_view`](crate::Ui::set_tooltip_view).
pub fn tooltip<M>(tokens: &Tokens) -> impl Fn(&str) -> Element<M> + 'static + use<M> {
    let tokens = *tokens;
    move |words| {
        let colors = tokens.colors;
        row()
            .max_width(280.0)
            .padding_x(8.0)
            .padding_y(4.0)
            .radius(tokens.shapes.control_radius - 2.0)
            .fill(colors.panel)
            .border(1.0, colors.separator)
            .shadow(Shadow {
                color: colors.shadow,
                blur: 10.0,
                spread: 0.0,
                offset: [0.0, 3.0],
            })
            .typeset(tokens.fonts.body, colors.text)
            .child(text(Cow::from(words.to_owned())))
    }
}

/// A hairline between two groups, one above the other.
pub fn separator<M>(tokens: &Tokens) -> Element<M> {
    line(tokens).width(percent(100.0)).height(1.0)
}

/// A hairline between two groups side by side, as high as their row.
pub fn vertical_separator<M>(tokens: &Tokens) -> Element<M> {
    line(tokens).width(1.0).align_self(crate::Align::Stretch)
}

fn line<M>(tokens: &Tokens) -> Element<M> {
    row()
        .shrink(0.0)
        .fill(tokens.colors.separator)
        .decorative()
        .ignore_pointer()
}
