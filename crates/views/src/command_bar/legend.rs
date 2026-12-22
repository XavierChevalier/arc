//! What the keys do with the highlighted row.

use super::keys::cap;
use super::rows;
use crate::Element;
use crate::view::View;
use solstice_application::features::command_bar::CommandBar;
use solstice_application::state::WindowKind;
use solstice_domain::omnibox::{CommandBarMode, SuggestionTarget};
use solstice_ui::controls::{separator, shortcut_hint};
use solstice_ui::prelude::*;
use std::borrow::Cow;

pub(super) const HEIGHT: f32 = 34.0;

/// Below this only the main key fits.
const COMFORTABLE: f32 = 560.0;

type Words = Cow<'static, str>;

pub(super) fn view(view: &View<'_>, bar: &CommandBar, width: f32) -> Option<Element> {
    let target = &bar.suggestions.get(bar.selected)?.target;
    let mut hints = vec![("Enter", verb(view, bar.mode, target))];
    if width >= COMFORTABLE {
        hints.extend(others(view, bar, target));
    }
    let hints = hints.into_iter().enumerate().map(|(rank, (keys, words))| {
        let hint = hint(view, keys, words);
        // The usual way on one side, the others on the other.
        hint.when(rank == 0, |hint| hint.grow(1.0))
    });
    let tokens = view.tokens();
    Some(
        column()
            .key("legend")
            .shrink(0.0)
            .decorative()
            .child(separator(tokens))
            .child(
                row()
                    .height(HEIGHT - 1.0)
                    .padding_x(18.0)
                    .gap(18.0)
                    .children(hints),
            )
            .presence(Presence::fade().collapse(), motion::PANELS),
    )
}

fn hint(view: &View<'_>, keys: &'static str, words: Words) -> Element {
    let tokens = view.tokens();
    row()
        .key(keys)
        .gap(6.0)
        .font(tokens.fonts.label.size, tokens.fonts.label.line_height)
        .weight(500)
        .color(tokens.colors.text_muted)
        .enter(Presence::fade(), motion::FADE)
        .child(shortcut_hint(tokens, cap(view, keys)))
        .child(text(words).single_line())
}

fn verb(view: &View<'_>, mode: CommandBarMode, target: &SuggestionTarget) -> Words {
    let words = view.words;
    match (target, mode) {
        (SuggestionTarget::Archived { .. }, _) => words.bar_bring_back(),
        (SuggestionTarget::Space { .. }, _) => words.bar_go_to_space(),
        (SuggestionTarget::Action { .. }, _) => words.bar_run(),
        (SuggestionTarget::Calculation { .. }, _) => words.bar_copy(),
        (_, CommandBarMode::AddSplit) => words.bar_show_beside(),
        (SuggestionTarget::Tab { .. }, _) => words.bar_go_to_tab(),
        (_, CommandBarMode::EditAddress) => words.bar_go_there(),
        _ => words.bar_open(),
    }
}

fn others(
    view: &View<'_>,
    bar: &CommandBar,
    target: &SuggestionTarget,
) -> Vec<(&'static str, Words)> {
    let words = view.words;
    let is_tab = matches!(target, SuggestionTarget::Tab { .. });
    let is_page = matches!(
        target,
        SuggestionTarget::Navigate { .. }
            | SuggestionTarget::Search { .. }
            | SuggestionTarget::History { .. }
    );
    let can_split = bar.mode != CommandBarMode::AddSplit
        && view.window.kind != WindowKind::Mini
        && view.state.active_tab(view.window).is_some();
    [
        (rows::forgettable(bar).is_some()).then(|| ("Shift+Delete", words.bar_forget())),
        (is_page && bar.mode == CommandBarMode::EditAddress)
            .then(|| ("Alt+Enter", words.bar_in_new_tab())),
        is_page.then(|| ("CmdOrCtrl+Enter", words.bar_in_background())),
        ((is_page || is_tab) && can_split).then(|| ("Shift+Enter", words.bar_beside())),
    ]
    .into_iter()
    .flatten()
    .collect()
}
