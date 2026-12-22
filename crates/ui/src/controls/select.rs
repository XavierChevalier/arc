use super::Tokens;
use super::button::picto;
use super::menu::{item, sheet};
use super::tokens::over;
use crate::element::{Element, row, text};
use crate::motion;
use crate::style::{LayoutStyle, PaintStyle, TextStyle, percent};
use accesskit::Role;
use std::borrow::Cow;
use std::rc::Rc;

/// One choice among many, unfolded on demand. `placeholder` shows while nothing is chosen.
pub fn select<M: Clone + 'static, W: Into<Cow<'static, str>>>(
    tokens: &Tokens,
    label: impl Into<Cow<'static, str>>,
    choices: impl IntoIterator<Item = (W, M)>,
    chosen: Option<usize>,
    placeholder: impl Into<Cow<'static, str>>,
) -> Element<M> {
    let tokens = *tokens;
    let colors = tokens.colors;
    let choices = choices
        .into_iter()
        .map(|(words, message)| (words.into(), message));
    let choices: Rc<[(Cow<'static, str>, M)]> = choices.collect();
    let current = chosen
        .and_then(|chosen| choices.get(chosen))
        .map(|(words, _)| words.clone());
    let ink = if current.is_some() {
        colors.text
    } else {
        colors.text_muted
    };
    let placeholder = placeholder.into();
    let shown = text(current.clone().unwrap_or_else(|| placeholder.clone()));
    row()
        .role(Role::ComboBox)
        .label(label)
        .when(current.is_none(), |field| {
            field.description(placeholder.clone())
        })
        .value(current.unwrap_or_default())
        .height(tokens.shapes.control_height)
        .min_width(120.0)
        .gap(6.0)
        .padding_left(12.0)
        .padding_right(6.0)
        .radius(tokens.shapes.control_radius)
        .fill(colors.surface)
        .typeset(tokens.fonts.body, ink)
        .transition(motion::TOUCH)
        .when_hovered(|s| s.fill(over(colors.hover, colors.surface)))
        .when_open(|s| s.fill(over(colors.pressed, colors.surface)))
        .when_disabled(|s| s.color(colors.text_disabled))
        .focus_ring(&tokens)
        .child(shown.truncate().grow(1.0).min_width(0.0).decorative())
        .child(picto(&tokens, "chevron-down").color(colors.text_muted))
        .popup(move || list(&tokens, &choices, chosen))
}

fn list<M: Clone + 'static>(
    tokens: &Tokens,
    choices: &[(Cow<'static, str>, M)],
    chosen: Option<usize>,
) -> Element<M> {
    let count = choices.len();
    let options = choices.iter().enumerate().map(|(rank, (words, message))| {
        let holds = chosen == Some(rank);
        let tick = holds.then(|| picto(tokens, "check").color(tokens.colors.accent));
        let option = item(tokens)
            .key(("choice", rank as u64))
            .role(Role::ListBoxOption)
            .selected(holds)
            .position(rank + 1, count)
            .revealed(holds)
            .on_click(message.clone())
            .dismisses()
            .child(text(words.clone()).single_line().fill_space())
            .children(tick);
        // The list opens on what is chosen already.
        if holds { option.autofocus() } else { option }
    });
    // At least as wide as what opened it.
    sheet(tokens)
        .role(Role::ListBox)
        .min_width(percent(100.0))
        .children(options)
}
