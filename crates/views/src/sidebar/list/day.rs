//! Between the pinned items and the tabs of the day.

use crate::Element;
use crate::sidebar::kit::Kit;
use crate::sidebar::parts::{label, small_button};
use solstice_application::features::command_bar::CommandBarCommand;
use solstice_application::features::tabs::TabCommand;
use solstice_domain::layout::{ROW_HEIGHT, ROW_RADIUS};
use solstice_domain::omnibox::CommandBarMode;
use solstice_domain::shortcuts::ids;
use solstice_ui::prelude::*;

/// Room for the longest label.
const WIDEST: f32 = 90.0;

/// A line with the name of the day; what can be done with it shows when the pointer comes.
pub(super) fn separator(kit: &Kit, busy: bool) -> Element {
    let (colors, words) = (kit.tokens.colors, kit.words);
    // The line gives way to them.
    let hidden = |button: Element| {
        button
            .max_width(0.0)
            .opacity(0.0)
            .when_group_hovered(|s| s.max_width(WIDEST).opacity(1.0))
            .when_focus_visible(|s| s.max_width(WIDEST).opacity(1.0))
    };
    let sort = small_button(&kit.tokens, "sort", words.sidebar_sort_by_site())
        .key("sort")
        .on_click(TabCommand::SortBySite.into());
    let clear = row()
        .key("clear")
        .height(22.0)
        .centered()
        .radius(11.0)
        .shrink(0.0)
        .role(Role::Button)
        .label(words.sidebar_clear())
        .tooltip(words.sidebar_clear_note())
        .color(colors.text_muted)
        .transition(motion::TOUCH)
        .when_hovered(|s| s.fill(colors.hover).color(colors.text))
        .when_pressed(|s| s.fill(colors.pressed))
        .when_focus_visible(|s| s.border(2.0, colors.accent))
        .on_click(TabCommand::ClearToday.into())
        .child(
            text(words.sidebar_clear())
                .font(11.0, 14.0)
                .weight(600)
                .single_line()
                .margin_x(8.0),
        );
    let line = column()
        .height(1.0)
        .grow(1.0)
        .margin_left(8.0)
        .margin_right(6.0)
        .fill(colors.separator);
    row()
        .full_width()
        .padding_left(9.0)
        .padding_right(2.0)
        .hover_group()
        .child(label(&kit.tokens, words.sidebar_today()).heading(3))
        .child(line)
        .when(busy, |row| row.child(hidden(sort)).child(hidden(clear)))
}

pub(super) fn new_tab(kit: &Kit) -> Element {
    let colors = kit.tokens.colors;
    let keys = kit.shortcut(ids::NEW_TAB).map(|keys| {
        text(keys.to_owned())
            .font(11.0, 14.0)
            .color(colors.text_muted)
            .single_line()
            .opacity(0.0)
            .transition(motion::TOUCH)
            .when_group_hovered(|s| s.opacity(1.0))
            .decorative()
    });
    let button = row()
        .key("new-tab")
        .height(ROW_HEIGHT)
        .grow(1.0)
        .padding_left(9.0)
        .padding_right(10.0)
        .gap(8.0)
        .radius(ROW_RADIUS)
        .role(Role::Button)
        .label(kit.words.sidebar_new_tab())
        .color(colors.text_muted)
        .hover_group()
        .transition(motion::TOUCH)
        .when_hovered(|s| s.fill(colors.hover).color(colors.text))
        .when_pressed(|s| s.scale(0.985))
        .when_focus_visible(|s| s.border(2.0, colors.accent))
        .on_click(CommandBarCommand::Open(CommandBarMode::NewTab).into())
        .child(icon("plus").square(18.0).decorative())
        .child(text(kit.words.sidebar_new_tab()).truncate().fill_space())
        .children(keys);
    row().full_width().child(button)
}
