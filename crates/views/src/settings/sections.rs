//! The list of the sections, beside the one on screen.

use crate::Element;
use crate::library::parts;
use crate::view::View;
use solstice_application::features::settings::SettingsCommand;
use solstice_application::internal_page::SettingsSection;
use solstice_ui::prelude::*;
use std::borrow::Cow;

const WIDE: f32 = 212.0;
/// Only icons.
const NARROW: f32 = 58.0;
const PADDING: f32 = 12.0;
const GAP: f32 = 2.0;

const fn picto(section: SettingsSection) -> &'static str {
    match section {
        SettingsSection::General => "sliders",
        SettingsSection::Appearance => "palette",
        SettingsSection::Spaces => "sun",
        SettingsSection::Search => "search",
        SettingsSection::Links => "link",
        SettingsSection::Shortcuts => "keyboard",
        SettingsSection::Privacy => "shield",
        SettingsSection::Passwords => "key",
        SettingsSection::Downloads => "download",
        SettingsSection::Import => "package",
        SettingsSection::About => "info",
    }
}

pub(super) fn name(view: &View<'_>, section: SettingsSection) -> Cow<'static, str> {
    let words = view.words;
    match section {
        SettingsSection::General => words.settings_general(),
        SettingsSection::Appearance => words.settings_appearance(),
        SettingsSection::Spaces => words.settings_spaces(),
        SettingsSection::Search => words.settings_search(),
        SettingsSection::Links => words.settings_links(),
        SettingsSection::Shortcuts => words.settings_shortcuts(),
        SettingsSection::Privacy => words.settings_privacy(),
        SettingsSection::Passwords => words.settings_passwords(),
        SettingsSection::Downloads => words.settings_downloads(),
        SettingsSection::Import => words.settings_import(),
        SettingsSection::About => words.settings_about(),
    }
}

pub(super) fn view(view: &View<'_>, current: SettingsSection, is_narrow: bool) -> Element {
    let tokens = view.tokens();
    let tabs =
        SettingsSection::ALL.map(|section| tab(view, section, section == current, is_narrow));
    let list = column()
        .role(Role::TabList)
        .label(view.words.settings_sections())
        .arrow_keys(ArrowKeys::VERTICAL)
        .gap(GAP)
        .children(tabs)
        .child(ember(view, current));
    let title = parts::heading(tokens, view.words.settings_page())
        .padding_left(10.0)
        .padding_bottom(8.0);
    column()
        .width(if is_narrow { NARROW } else { WIDE })
        .shrink(0.0)
        .full_height()
        .scroll_y()
        .padding(PADDING)
        .padding_top(if is_narrow { 24.0 } else { 30.0 })
        .when(!is_narrow, |side| side.child(title))
        .child(list)
}

/// One bar for the whole list: it slides from a section to the other.
fn ember(view: &View<'_>, current: SettingsSection) -> Element {
    let tokens = view.tokens();
    let height = tokens.shapes.row_height;
    let rank = SettingsSection::ALL.iter().position(|it| *it == current);
    row()
        .key("ember")
        .absolute()
        .left(0.0)
        .top(rank.unwrap_or(0) as f32 * (height + GAP) + 8.0)
        .size(3.0, height - 16.0)
        .radius(1.5)
        .fill(tokens.colors.accent)
        .transition(motion::ROWS)
        .ignore_pointer()
        .decorative()
}

fn tab(view: &View<'_>, section: SettingsSection, is_current: bool, is_narrow: bool) -> Element {
    let tokens = view.tokens();
    let colors = tokens.colors;
    let name = name(view, section);
    let ink = if is_current {
        colors.text
    } else {
        colors.text_muted
    };
    let raised = Shadow {
        color: colors.shadow,
        blur: 3.0,
        spread: 0.0,
        offset: [0.0, 1.0],
    };
    let tab = row()
        .key(("tab", section as u64))
        .role(Role::Tab)
        .label(name.clone())
        .selected(is_current)
        .height(tokens.shapes.row_height)
        .shrink(0.0)
        .gap(10.0)
        .radius(9.0)
        .color(ink)
        .transition(motion::TOUCH)
        .when_hovered(move |s| s.fill(colors.hover).color(colors.text))
        .when_selected(move |s| s.fill(colors.selected).shadow(raised).color(colors.text))
        .when_pressed(move |s| s.fill(colors.pressed))
        .on_click(SettingsCommand::Open(section).into())
        .child(icon(picto(section)).square(tokens.shapes.icon).decorative());
    let tab = parts::focus_ring(tokens, tab);
    if is_narrow {
        return tab.justify(Justify::Center).tooltip(name);
    }
    let words = parts::body(tokens, name)
        .color(ink)
        .weight(if is_current { 500 } else { 400 })
        .single_line()
        .fill_space();
    tab.padding_left(12.0).padding_right(8.0).child(words)
}
