//! Pieces shared by the sections of the settings.

use super::sections;
use crate::Element;
use crate::library::parts::{self, INDENT, detail, focus_ring};
use crate::view::View;
use solstice_application::Command;
use solstice_application::features::settings::SettingsCommand;
use solstice_application::internal_page::SettingsSection;
use solstice_domain::settings::Settings;
use solstice_ui::TextField;
use solstice_ui::controls::{Tokens, switch, text_input, with_problem};
use solstice_ui::prelude::*;
use std::borrow::Cow;

pub(super) type Words = Cow<'static, str>;

/// Inside the edge of a group.
const EDGE: f32 = 4.0;
/// Inside the edge of a row.
const PADDING: f32 = 11.0;

/// The settings as they would be after `change`, to be sent back.
pub(super) fn change(view: &View<'_>, change: impl FnOnce(&mut Settings)) -> Command {
    let mut settings = (*view.state.settings).clone();
    change(&mut settings);
    SettingsCommand::Replace(Box::new(settings)).into()
}

/// A whole section: its name and its tools stay, the groups scroll.
pub(super) fn page(
    view: &View<'_>,
    section: SettingsSection,
    tools: Vec<Element>,
    groups: impl IntoIterator<Item = Element>,
) -> Element {
    let groups = column()
        .gap(28.0)
        .padding_top(8.0)
        .padding_bottom(64.0)
        .children(groups);
    let content = column().scroll_y().child(parts::measured(groups));
    parts::page(view, sections::name(view, section), tools, content)
}

/// Settings about the same thing, on a surface of their own.
#[must_use = "a group shows up only once turned into an element"]
pub(super) struct Group {
    heading: Option<Words>,
    hint: Option<Words>,
    tool: Option<Element>,
    rows: Vec<Element>,
}

impl Group {
    pub(super) const fn untitled() -> Self {
        Self {
            heading: None,
            hint: None,
            tool: None,
            rows: Vec::new(),
        }
    }

    pub(super) fn new(heading: impl Into<Words>) -> Self {
        Self {
            heading: Some(heading.into()),
            ..Self::untitled()
        }
    }

    /// What the settings have in common, under the heading.
    pub(super) fn hint(self, hint: impl Into<Words>) -> Self {
        Self {
            hint: Some(hint.into()),
            ..self
        }
    }

    /// At the end of the line of the heading: the button that adds a row.
    pub(super) fn tool(self, tool: Element) -> Self {
        Self {
            tool: Some(tool),
            ..self
        }
    }

    pub(super) fn row(mut self, row: Element) -> Self {
        self.rows.push(row);
        self
    }

    pub(super) fn rows(mut self, rows: impl IntoIterator<Item = Element>) -> Self {
        self.rows.extend(rows);
        self
    }

    pub(super) const fn is_empty(&self) -> bool {
        self.rows.is_empty()
    }

    pub(super) fn element(self, view: &View<'_>) -> Element {
        let tokens = view.tokens();
        let line = tokens.colors.separator;
        let rows = self.rows.into_iter().enumerate().map(|(rank, row)| {
            // Between two rows. It goes with the row below.
            row.when(rank > 0, |row| row.child(hairline(line)))
        });
        let surface = parts::group(view).padding(EDGE).children(rows);
        if self.heading.is_none() {
            return surface;
        }
        let words = column()
            .fill_space()
            .gap(3.0)
            .children(self.heading.map(|words| parts::heading(tokens, words)))
            .children(self.hint.map(|words| detail(tokens, words)));
        let header = row()
            .align(Align::End)
            .gap(16.0)
            .padding_left(INDENT)
            .child(words)
            .children(self.tool);
        column().gap(9.0).child(header).child(surface)
    }
}

fn hairline(color: Color) -> Element {
    row()
        .key("hairline")
        .absolute()
        .top(-0.5)
        .left(PADDING)
        .right(PADDING)
        .height(1.0)
        .fill(color)
        .decorative()
        .ignore_pointer()
}

/// The box of a row.
pub(super) fn line() -> Element {
    row()
        .min_height(54.0)
        .gap_x(20.0)
        .gap_y(8.0)
        .padding_x(PADDING)
        .padding_y(10.0)
        .radius(8.0)
}

/// The words of a row: what it is, then what it changes.
pub(super) fn words(tokens: &Tokens, title: Words, hint: Option<Words>) -> Element {
    column()
        .gap(2.0)
        .min_width(0.0)
        .child(parts::body(tokens, title).weight(500))
        .children(hint.map(|hint| detail(tokens, hint).key("hint")))
}

/// A setting whose control stands at the end of its line, or under it when there is no room.
pub(super) fn setting(
    view: &View<'_>,
    title: impl Into<Words>,
    hint: Option<Words>,
    control: Element,
) -> Element {
    let words = words(view.tokens(), title.into(), hint);
    line()
        .wrap()
        .child(words.grow(1.0).basis(240.0))
        .child(control.shrink(0.0))
}

/// Something on or off. The whole row can be pressed.
pub(super) fn switch_row(
    view: &View<'_>,
    title: impl Into<Words>,
    hint: impl Into<Words>,
    on: bool,
    toggle: Command,
) -> Element {
    let tokens = &view.look.on_panel();
    let colors = tokens.colors;
    let (title, hint) = (title.into(), hint.into());
    // Only the picture of a switch: the row is the control.
    let knob = switch(tokens, "", on, toggle.clone())
        .decorative()
        .skip_tab(true)
        .ignore_pointer();
    let row = line()
        .role(Role::Switch)
        .label(title.clone())
        .description(hint.clone())
        .checked(on)
        .transition(motion::TOUCH)
        .when_hovered(move |s| s.fill(colors.hover))
        .when_pressed(move |s| s.fill(colors.pressed))
        .when_disabled(|s| s.opacity(0.55))
        .on_click(toggle)
        .child(words(tokens, title, Some(hint)).fill_space())
        .child(knob);
    focus_ring(tokens, row)
}

/// A field of a form, under its name, above what helps to fill it.
#[must_use = "a field shows up only once turned into an element"]
pub(super) struct Field {
    pub(super) label: Words,
    pub(super) hint: Option<Words>,
    pub(super) problem: Option<Words>,
    pub(super) input: TextField<Command>,
}

impl Field {
    /// The one to fill first: it takes the keyboard when the form opens.
    pub(super) fn first(self, view: &View<'_>) -> Element {
        self.build(view, Element::autofocus)
    }

    pub(super) fn element(self, view: &View<'_>) -> Element {
        self.build(view, |input| input)
    }

    fn build(self, view: &View<'_>, prepare: impl FnOnce(Element) -> Element) -> Element {
        let tokens = &view.look.on_panel();
        let label = detail(tokens, self.label.clone()).weight(500);
        let input = prepare(text_input(tokens, self.label, self.input));
        let has_problem = self.problem.is_some();
        let hint = self.hint.filter(|_| !has_problem);
        column()
            .gap(5.0)
            .min_width(0.0)
            .child(label.decorative())
            .child(with_problem(tokens, input, self.problem))
            .children(hint.map(|hint| detail(tokens, hint)))
    }
}

/// A form, among the rows of a group. It makes room for itself.
pub(super) fn form(fields: impl IntoIterator<Item = Element>, buttons: [Element; 2]) -> Element {
    let buttons = row().justify(Justify::End).gap(8.0).children(buttons);
    column()
        .role(Role::Form)
        .gap(14.0)
        .padding_x(PADDING)
        .padding_y(14.0)
        .children(fields)
        .child(buttons)
        .presence(Presence::fade().collapse(), motion::ROWS)
}
