//! A page cut into sections: their list at the side, and the one on screen in the rest.

use super::parts;
use crate::Element;
use crate::view::View;
use solstice_application::Command;
use solstice_ui::controls::{Tokens, Tone, badge};
use solstice_ui::prelude::*;
use std::borrow::Cow;

pub(super) const WIDE: f32 = 212.0;
/// Only icons.
pub(super) const NARROW: f32 = 58.0;
const PADDING: f32 = 12.0;
const GAP: f32 = 2.0;

type Words = Cow<'static, str>;

pub(crate) struct Section {
    pub(crate) name: Words,
    pub(crate) picto: &'static str,
    pub(crate) open: Command,
    /// What goes on there: a number, and what it counts.
    pub(crate) count: Option<(usize, Words)>,
}

pub(crate) struct Side {
    pub(crate) title: Words,
    /// For assistive technologies.
    pub(crate) label: Words,
    pub(crate) sections: Vec<Section>,
    /// The rank of the section on screen.
    pub(crate) current: usize,
    /// When there is no room for names.
    pub(crate) is_narrow: bool,
}

/// The whole page.
pub(crate) fn page(view: &View<'_>, side: Side, content: Element) -> Element {
    let content = column()
        .key(("section", side.current as u64))
        .fill_space()
        .full_height()
        .child(content)
        .enter(Presence::fade().slide(0.0, 8.0), motion::PANELS);
    row()
        .full()
        .align(Align::Stretch)
        .fill(view.tokens().colors.panel)
        .child(list(view.tokens(), side))
        .child(content)
}

fn list(tokens: &Tokens, side: Side) -> Element {
    let Side {
        title,
        label,
        sections,
        current,
        is_narrow,
    } = side;
    let sections = sections.into_iter().enumerate();
    let tabs: Vec<_> = sections
        .map(|(rank, section)| tab(tokens, section, rank == current, is_narrow))
        .collect();
    let list = column()
        .role(Role::TabList)
        .label(label)
        .arrow_keys(ArrowKeys::VERTICAL)
        .gap(GAP)
        .children(tabs)
        .child(ember(tokens, current));
    let title = parts::heading(tokens, title)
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
fn ember(tokens: &Tokens, current: usize) -> Element {
    let height = tokens.shapes.row_height;
    row()
        .key("ember")
        .absolute()
        .left(0.0)
        .top(current as f32 * (height + GAP) + 8.0)
        .size(3.0, height - 16.0)
        .radius(1.5)
        .fill(tokens.colors.accent)
        .transition(motion::ROWS)
        .ignore_pointer()
        .decorative()
}

fn tab(tokens: &Tokens, section: Section, is_current: bool, is_narrow: bool) -> Element {
    let Section {
        name,
        picto,
        open,
        count,
    } = section;
    let colors = tokens.colors;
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
    let (count, meaning) = count.unzip();
    let tab = row()
        .key(picto)
        .role(Role::Tab)
        .label(name.clone())
        .when_some(meaning, Element::description)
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
        .on_click(open)
        .child(icon(picto).square(tokens.shapes.icon).decorative());
    let tab = parts::focus_ring(tokens, tab);
    if is_narrow {
        return tab.justify(Justify::Center).tooltip(name);
    }
    let words = parts::body(tokens, name)
        .color(ink)
        .weight(if is_current { 500 } else { 400 })
        .single_line()
        .fill_space();
    let count = count.map(|count| {
        badge(tokens, Tone::Neutral, count.to_string())
            .key("count")
            .decorative()
            .presence(Presence::fade().scale(0.7), motion::ROWS)
    });
    tab.padding_left(12.0)
        .padding_right(8.0)
        .child(words)
        .children(count)
}
