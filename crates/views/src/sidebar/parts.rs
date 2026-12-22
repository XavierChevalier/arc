//! Small things that several parts of the sidebar share.

use crate::Element;
use solstice_application::Command;
use solstice_application::features::sidebar::SidebarCommand;
use solstice_application::features::tabs::TabCommand;
use solstice_domain::ids::ItemId;
use solstice_ui::controls::Tokens;
use solstice_ui::prelude::*;
use std::borrow::Cow;

/// Side of the buttons at the end of a row.
pub(super) const SMALL: f32 = 22.0;

/// A round button that fits in a row. The label is its name and its tooltip.
pub(crate) fn small_button(
    tokens: &Tokens,
    name: &'static str,
    label: impl Into<Cow<'static, str>>,
) -> Element {
    let colors = tokens.colors;
    let label = label.into();
    row()
        .square(SMALL)
        .shrink(0.0)
        .centered()
        .radius(SMALL / 2.0)
        .role(Role::Button)
        .label(label.clone())
        .tooltip(label)
        .color(colors.text_muted)
        .transition(motion::TOUCH)
        .when_hovered(|s| s.fill(colors.hover).color(colors.text))
        .when_pressed(|s| s.fill(colors.pressed).scale(0.92))
        .when_open(|s| s.fill(colors.pressed).color(colors.text))
        .when_focus_visible(|s| s.border(2.0, colors.accent))
        .child(icon(name).square(14.0).decorative())
}

/// Keeps a button out of the way until the pointer comes over its group, or the keyboard on it.
/// It takes no room meanwhile: titles need it.
pub(super) fn on_approach(button: Element) -> Element {
    button
        .width(0.0)
        .opacity(0.0)
        .when_group_hovered(|s| s.width(SMALL).opacity(1.0))
        .when_focus_visible(|s| s.width(SMALL).opacity(1.0))
        .when_open(|s| s.width(SMALL).opacity(1.0))
}

/// The surface that tells which row is on screen.
pub(super) fn raised(tokens: &Tokens) -> Shadow {
    Shadow {
        color: tokens.colors.shadow.alpha(0.5),
        blur: 3.0,
        spread: 0.0,
        offset: [0.0, 1.0],
    }
}

/// The name of a list or of a group.
pub(super) fn label(tokens: &Tokens, words: impl Into<Cow<'static, str>>) -> Element {
    text(words)
        .font(11.0, 14.0)
        .weight(600)
        .color(tokens.colors.text_muted)
        .single_line()
}

/// A name being typed where it is shown. Enter and a click elsewhere keep it, Escape does not.
pub(super) fn rename_field(
    tokens: &Tokens,
    label: impl Into<Cow<'static, str>>,
    name: &str,
    rename: impl Fn(String) -> Command + 'static,
) -> Element {
    let colors = tokens.colors;
    text_field(name)
        .in_place()
        .select_all_on_focus()
        .on_submit(rename)
        .on_cancel(SidebarCommand::StopRenaming.into())
        .selection_color(colors.accent.alpha(0.35))
        .caret_color(colors.accent)
        .element()
        .key("rename")
        .label(label)
        .autofocus()
        .fill_space()
        .height(24.0)
        .margin_left(-6.0)
        .padding_x(6.0)
        .align(Align::Center)
        .radius(6.0)
        .fill(colors.surface)
        .border(1.5, colors.accent)
        .color(colors.text)
}

/// What carrying a row to the next place would do.
pub(super) fn step(item: ItemId, down: bool) -> Command {
    TabCommand::Step { item, down }.into()
}
