//! Forgetting: since when, and what.

use super::parts::{Group, Words, line, setting, words};
use super::privacy::remark;
use crate::Element;
use crate::library::parts::focus_ring;
use crate::view::View;
use solstice_application::features::library::{Clearing, HistoryCommand};
use solstice_application::features::settings::SettingsCommand;
use solstice_application::state::WindowKind;
use solstice_domain::library::TimeRange;
use solstice_ui::controls::{ButtonLook, button, checkbox, select};
use solstice_ui::prelude::*;

const RANGES: [TimeRange; 5] = [
    TimeRange::LastHour,
    TimeRange::LastDay,
    TimeRange::LastWeek,
    TimeRange::LastMonth,
    TimeRange::All,
];

pub(super) fn group(view: &View<'_>) -> Group {
    let texts = view.words;
    let group = Group::new(texts.settings_clear());
    if view.window.kind == WindowKind::Private {
        return group.row(remark(view, texts.settings_clear_private()));
    }
    let workspace = &view.state.workspace;
    let profile = view.state.active_profile(view.window);
    let profile = profile.and_then(|profile| workspace.profile(profile));
    let several = workspace.profiles().len() > 1;
    let group = match profile.filter(|_| several) {
        Some(profile) => group.hint(texts.settings_clear_of(&profile.name)),
        None => group,
    };
    let chosen = view.state.settings_form.clearing();
    group
        .row(period(view, chosen))
        .rows([
            tick_row(
                view,
                texts.settings_clear_history(),
                texts.settings_clear_history_hint(),
                chosen.history,
                Clearing {
                    history: !chosen.history,
                    ..chosen
                },
            ),
            tick_row(
                view,
                texts.settings_clear_cookies(),
                texts.settings_clear_cookies_hint(),
                chosen.site_data,
                Clearing {
                    site_data: !chosen.site_data,
                    ..chosen
                },
            ),
            tick_row(
                view,
                texts.settings_clear_cache(),
                texts.settings_clear_cache_hint(),
                chosen.cache,
                Clearing {
                    cache: !chosen.cache,
                    ..chosen
                },
            ),
        ])
        .row(clear(view, chosen))
}

fn choose(clearing: Clearing) -> solstice_application::Command {
    SettingsCommand::ChooseClearing(clearing).into()
}

fn period(view: &View<'_>, chosen: Clearing) -> Element {
    let texts = view.words;
    let rank = RANGES.iter().position(|range| *range == chosen.range);
    let choices = RANGES.map(|range| (texts.period(range), choose(Clearing { range, ..chosen })));
    let title = texts.settings_period();
    let control = select(&view.look.on_panel(), title.clone(), choices, rank, "");
    setting(view, title, None, control)
}

/// Something to forget, or to keep. The whole row can be pressed.
fn tick_row(view: &View<'_>, title: Words, hint: Words, on: bool, toggled: Clearing) -> Element {
    let tokens = &view.look.on_panel();
    let colors = tokens.colors;
    // Only the picture of a box: the row is the control.
    let tick = checkbox(tokens, "", on, choose(toggled))
        .decorative()
        .skip_tab(true)
        .ignore_pointer()
        .padding_x(0.0)
        .margin_left(0.0)
        .gap(0.0);
    let row = line()
        .role(Role::CheckBox)
        .label(title.clone())
        .description(hint.clone())
        .checked(on)
        .gap_x(12.0)
        .transition(motion::TOUCH)
        .when_hovered(move |s| s.fill(colors.hover))
        .when_pressed(move |s| s.fill(colors.pressed))
        .on_click(choose(toggled))
        .child(tick)
        .child(words(tokens, title, Some(hint)).fill_space());
    focus_ring(tokens, row)
}

/// The core asks once more before it forgets anything.
fn clear(view: &View<'_>, chosen: Clearing) -> Element {
    let nothing = !(chosen.history || chosen.site_data || chosen.cache);
    let clear = button(
        &view.look.on_panel(),
        ButtonLook::Danger,
        view.words.settings_clear_button(),
    )
    .on_click(HistoryCommand::Clear(chosen).into())
    .disabled(nothing);
    line().justify(Justify::End).child(clear)
}
