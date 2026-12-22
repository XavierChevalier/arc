//! The list of what the library holds, beside the page on screen.

use super::parts;
use crate::Element;
use crate::view::View;
use solstice_application::features::library::LibraryCommand;
use solstice_application::internal_page::LibrarySection;
use solstice_domain::library::DownloadStatus;
use solstice_ui::controls::{Tone, badge};
use solstice_ui::prelude::*;
use std::borrow::Cow;

pub(super) const WIDE: f32 = 212.0;
/// Only icons.
pub(super) const NARROW: f32 = 58.0;
const PADDING: f32 = 12.0;
const GAP: f32 = 2.0;

const SECTIONS: [(LibrarySection, &str); 6] = [
    (LibrarySection::Archive, "archive"),
    (LibrarySection::History, "history"),
    (LibrarySection::Downloads, "download"),
    (LibrarySection::Boards, "board"),
    (LibrarySection::Notes, "note"),
    (LibrarySection::Tweaks, "brush"),
];

fn name(view: &View<'_>, section: LibrarySection) -> Cow<'static, str> {
    let words = view.words;
    match section {
        LibrarySection::Archive => words.library_archive(),
        LibrarySection::History => words.library_history(),
        LibrarySection::Downloads => words.library_downloads(),
        LibrarySection::Boards => words.library_boards(),
        LibrarySection::Notes => words.library_notes(),
        LibrarySection::Tweaks => words.library_tweaks(),
    }
}

pub(super) fn view(view: &View<'_>, current: LibrarySection, is_narrow: bool) -> Element {
    let tokens = view.tokens();
    let rank = SECTIONS.iter().position(|(section, _)| *section == current);
    let top = rank.unwrap_or(0) as f32 * (tokens.shapes.row_height + GAP);
    // One bar for the whole list: it slides from a section to the other.
    let ember = row()
        .key("ember")
        .absolute()
        .left(0.0)
        .top(top + 8.0)
        .size(3.0, tokens.shapes.row_height - 16.0)
        .radius(1.5)
        .fill(tokens.colors.accent)
        .transition(motion::ROWS)
        .ignore_pointer()
        .decorative();
    let sections =
        SECTIONS.map(|(section, icon)| tab(view, section, icon, section == current, is_narrow));
    let list = column()
        .role(Role::TabList)
        .label(view.words.library_sections())
        .arrow_keys(ArrowKeys::VERTICAL)
        .gap(GAP)
        .children(sections)
        .child(ember);
    let title = parts::heading(tokens, view.words.library_page())
        .padding_left(10.0)
        .padding_bottom(8.0);
    column()
        .width(if is_narrow { NARROW } else { WIDE })
        .shrink(0.0)
        .full_height()
        .padding(PADDING)
        .padding_top(if is_narrow { 24.0 } else { 30.0 })
        .when(!is_narrow, |side| side.child(title))
        .child(list)
}

fn tab(
    view: &View<'_>,
    section: LibrarySection,
    picto: &'static str,
    is_current: bool,
    is_narrow: bool,
) -> Element {
    let tokens = view.tokens();
    let colors = tokens.colors;
    let name = name(view, section);
    let running = view.state.downloads.iter();
    let running = running
        .filter(|download| download.status == DownloadStatus::InProgress)
        .count();
    let counts = section == LibrarySection::Downloads && running > 0;
    let count = (counts && !is_narrow).then(|| {
        badge(tokens, Tone::Neutral, running.to_string())
            .key("count")
            .decorative()
            .presence(Presence::fade().scale(0.7), motion::ROWS)
    });
    let color = if is_current {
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
        .key(picto)
        .role(Role::Tab)
        .label(name.clone())
        .when(counts, |tab| {
            tab.description(view.words.downloads_running(running))
        })
        .selected(is_current)
        .height(tokens.shapes.row_height)
        .gap(10.0)
        .radius(9.0)
        .color(color)
        .transition(motion::TOUCH)
        .when_hovered(move |s| s.fill(colors.hover).color(colors.text))
        .when_selected(move |s| s.fill(colors.selected).shadow(raised).color(colors.text))
        .when_pressed(move |s| s.fill(colors.pressed))
        .on_click(LibraryCommand::Open(section).into())
        .child(icon(picto).square(tokens.shapes.icon).decorative());
    let tab = parts::focus_ring(tokens, tab);
    if is_narrow {
        return tab.justify(Justify::Center).tooltip(name);
    }
    let words = parts::body(tokens, name)
        .color(color)
        .weight(if is_current { 500 } else { 400 })
        .single_line()
        .fill_space();
    tab.padding_left(12.0)
        .padding_right(8.0)
        .child(words)
        .children(count)
}
