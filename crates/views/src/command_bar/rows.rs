//! The suggestions, and the highlight that slides from one to the other.

use super::keys::{Held, command_of};
use super::{INSET, pictogram};
use crate::Element;
use crate::view::View;
use solstice_application::features::command_bar::{CommandBar, CommandBarCommand};
use solstice_domain::ids::SpaceId;
use solstice_domain::omnibox::{CommandBarMode, Suggestion, SuggestionTarget};
use solstice_domain::page::Disposition;
use solstice_ui::ElementKey;
use solstice_ui::controls::{separator, shortcut_hint};
use solstice_ui::prelude::*;
use std::borrow::Cow;
use std::ops::Range;

const ROW: f32 = 40.0;
/// Under this width of the card, a row only says what it is called.
const ROOM_FOR_KINDS: f32 = 400.0;
const RADIUS: f32 = 9.0;
/// The row cut at the end tells that there are more.
const MOST: f32 = 10.65;

/// The highlighted row, if it is a page of the history: it can be forgotten.
pub(super) fn forgettable(bar: &CommandBar) -> Option<usize> {
    let row = bar.suggestions.get(bar.selected)?;
    matches!(row.target, SuggestionTarget::History { .. }).then_some(bar.selected)
}

/// The list grows and shrinks with its rows, up to `room`; then it scrolls.
pub(super) fn view(view: &View<'_>, bar: &CommandBar, room: f32) -> Element {
    let count = bar.suggestions.len();
    let nothing = count == 0 && bar.mode == CommandBarMode::Actions && !bar.text.trim().is_empty();
    let lines = if nothing { 1 } else { count };
    let whole = ROW.mul_add(lines as f32, 2.0 * INSET + 1.0);
    let height = if lines == 0 {
        0.0
    } else {
        whole.min((ROW * MOST).min(room))
    };
    let rows = bar.suggestions.iter().enumerate();
    let rows = rows.map(|(index, row)| suggestion(view, bar, index, row));
    let list = column()
        .role(Role::ListBox)
        .label(view.words.bar_suggestions())
        .height(whole)
        .shrink(0.0)
        .padding(INSET)
        .when(count > 0, |list| list.child(highlight(view, bar.selected)))
        .children(rows);
    column()
        .key("rows")
        .height(height)
        .shrink(0.0)
        .clip()
        .transition_of([Property::Height], motion::PANELS)
        .child(separator(view.tokens()))
        .child(
            column()
                .key("list")
                .grow(1.0)
                .basis(0.0)
                .min_height(0.0)
                .scroll_y()
                .child(if nothing { no_action(view) } else { list }),
        )
}

fn no_action(view: &View<'_>) -> Element {
    row()
        .height(ROW + 2.0 * INSET)
        .centered()
        .color(view.tokens().colors.text_muted)
        .live()
        .child(text(view.words.bar_no_action()))
}

/// A raised surface with an ember bar, as for the selected row of the sidebar.
fn highlight(view: &View<'_>, selected: usize) -> Element {
    let colors = view.tokens().colors;
    let bar = row()
        .width(3.0)
        .height(18.0)
        .margin_left(1.0)
        .radius(1.5)
        .fill(colors.accent);
    row()
        .key("highlight")
        .absolute()
        .left(INSET)
        .right(INSET)
        .top(ROW.mul_add(selected as f32, INSET))
        .height(ROW)
        .radius(RADIUS)
        .fill(colors.hover)
        .decorative()
        .ignore_pointer()
        .transition(motion::ROWS)
        .child(bar)
}

fn suggestion(view: &View<'_>, bar: &CommandBar, index: usize, row_of: &Suggestion) -> Element {
    let tokens = view.tokens();
    let is_selected = index == bar.selected;
    let held = Held::of(view);
    let usual = bar.usual_disposition();
    let (kind, keys) = nature(view, bar, index, row_of);
    // What it is called matters more than what it is, which is said all the same.
    let shown = kind.clone();
    let shown = shown.filter(|_| view.layout.card.width >= ROOM_FOR_KINDS);
    row()
        .key(key(bar, row_of))
        .role(Role::ListBoxOption)
        .label(row_of.title.clone())
        .description(description(row_of, kind.as_deref(), keys.as_deref()))
        .selected(is_selected)
        // The first one is what was typed: the field already says it.
        .active(is_selected && index > 0)
        .revealed(is_selected)
        .position(index + 1, bar.suggestions.len())
        .skip_tab(true)
        .height(ROW)
        .shrink(0.0)
        .padding_x(12.0)
        .gap(12.0)
        .radius(RADIUS)
        .font(tokens.fonts.body.size, tokens.fonts.body.line_height)
        .color(tokens.colors.text)
        .glide(motion::ROWS)
        .enter(Presence::fade(), motion::FADE)
        .on_click_with(move |click| command_of(Some(index), held.clicked(click.modifiers, usual)))
        .on_middle_click(command_of(Some(index), Disposition::BackgroundTab))
        .when(!is_selected, |row| {
            row.on_point(CommandBarCommand::Select(index).into())
        })
        .child(pictogram::view(view, row_of))
        .child(words(view, row_of))
        .children(shown.map(|kind| {
            text(kind)
                .font(tokens.fonts.label.size, tokens.fonts.label.line_height)
                .weight(500)
                .color(tokens.colors.text_muted)
                .max_width(180.0)
                .shrink(0.0)
                .truncate()
        }))
        .children(keys.map(|keys| shortcut_hint(tokens, keys)))
}

/// The title and the address, which gives way first.
fn words(view: &View<'_>, row_of: &Suggestion) -> Element {
    let tokens = view.tokens();
    let strong = Highlight {
        weight: Some(700),
        ..Highlight::default()
    };
    let subtitle = shown_subtitle(row_of);
    // A long title must not leave its address with an ellipsis for all room.
    let has_address = subtitle.is_some();
    let title = marked(&row_of.title, &row_of.title_matches, strong)
        .weight(450)
        .truncate()
        .shrink(0.0)
        .max_width(percent(100.0))
        .when(has_address, |title| title.max_width(percent(72.0)));
    let address = subtitle.map(|subtitle| {
        let strong = Highlight {
            color: Some(tokens.colors.text),
            ..strong
        };
        marked(subtitle, &row_of.subtitle_matches, strong)
            .color(tokens.colors.text_muted)
            .truncate()
            .min_width(0.0)
    });
    row()
        .fill_space()
        .min_width(0.0)
        .gap(10.0)
        .child(title)
        .children(address)
}

fn marked(words: &str, matches: &[Range<usize>], style: Highlight) -> Element {
    text(words.to_owned()).highlight(matches.iter().cloned(), style)
}

/// The engine of a search and the shortcut of an action are shown at the end of the row.
fn shown_subtitle(row_of: &Suggestion) -> Option<&str> {
    let is_elsewhere = matches!(
        row_of.target,
        SuggestionTarget::Search { .. } | SuggestionTarget::Action { .. }
    );
    Some(row_of.subtitle.as_str()).filter(|words| !is_elsewhere && !words.is_empty())
}

/// What is said at the end of the row: what it is, and its shortcut.
fn nature(
    view: &View<'_>,
    bar: &CommandBar,
    index: usize,
    row_of: &Suggestion,
) -> (Option<Cow<'static, str>>, Option<String>) {
    let words = view.words;
    let kind = match &row_of.target {
        SuggestionTarget::Navigate { .. } => words.bar_kind_address(),
        // Its completions are obviously searches with the same engine.
        SuggestionTarget::Search { .. } if index > 0 && row_of.title != bar.text.trim() => {
            return (None, None);
        }
        SuggestionTarget::Search { .. } => row_of.subtitle.clone().into(),
        SuggestionTarget::Tab { space, .. } => tab_kind(view, *space),
        SuggestionTarget::History { .. } => words.bar_kind_history(),
        SuggestionTarget::Archived { .. } => words.bar_kind_archive(),
        SuggestionTarget::Space { .. } => words.bar_kind_space(),
        SuggestionTarget::Action { .. } => {
            let keys = Some(row_of.subtitle.clone()).filter(|keys| !keys.is_empty());
            let is_obvious = keys.is_some() || bar.mode == CommandBarMode::Actions;
            return ((!is_obvious).then(|| words.bar_kind_action()), keys);
        }
        SuggestionTarget::Calculation { .. } => words.bar_kind_result(),
    };
    (Some(kind), None)
}

fn tab_kind(view: &View<'_>, space: Option<SpaceId>) -> Cow<'static, str> {
    let workspace = view.state.workspace_of(view.window);
    let elsewhere = space
        .filter(|space| *space != view.window.space)
        .and_then(|space| workspace.space(space));
    elsewhere.map_or_else(
        || view.words.bar_kind_tab(),
        |space| view.words.bar_kind_tab_in(&space.name),
    )
}

/// All that the row shows besides its title.
fn description(row_of: &Suggestion, kind: Option<&str>, keys: Option<&str>) -> String {
    let parts = [shown_subtitle(row_of), kind, keys];
    parts.into_iter().flatten().collect::<Vec<_>>().join(", ")
}

/// What a row is, from one letter to the next. The rows that repeat what is typed stay the same
/// while it changes: they would blink at each letter otherwise.
fn key(bar: &CommandBar, row_of: &Suggestion) -> ElementKey {
    match &row_of.target {
        SuggestionTarget::Navigate { .. } => "address".into(),
        SuggestionTarget::Search { .. } if row_of.title == bar.text.trim() => "typed".into(),
        SuggestionTarget::Search { url, .. } => ("search", url.clone()).into(),
        SuggestionTarget::Tab { tab, .. } => ("tab", tab.0).into(),
        SuggestionTarget::History { url } => ("history", url.clone()).into(),
        SuggestionTarget::Archived { tab, .. } => ("archived", tab.0).into(),
        SuggestionTarget::Space { space } => ("space", space.0).into(),
        SuggestionTarget::Action { id } => ("action", (*id).to_owned()).into(),
        SuggestionTarget::Calculation { .. } => "result".into(),
    }
}
