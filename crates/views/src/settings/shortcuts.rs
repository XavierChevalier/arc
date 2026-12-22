//! Every action and its keys, by subject. Pressing the keys of an action records new ones.

use super::parts::{Group, Words, line, page};
use crate::Element;
use crate::library::parts::{body, detail, empty, focus_ring, on_demand, search_field};
use crate::view::View;
use solstice_application::features::settings::{Recording, RecordingProblem, SettingsCommand};
use solstice_application::internal_page::SettingsSection;
use solstice_domain::omnibox::match_text;
use solstice_domain::shortcuts::{ActionDefinition, Category, Problem, action, catalogue};
use solstice_ui::controls::{ButtonLook, button, icon_button, shortcut_hint};
use solstice_ui::prelude::*;

const CATEGORIES: [Category; 9] = [
    Category::Tabs,
    Category::Spaces,
    Category::Splits,
    Category::Page,
    Category::View,
    Category::Windows,
    Category::Library,
    Category::Tweaks,
    Category::Application,
];

pub(super) fn view(view: &View<'_>) -> Element {
    let words = view.words;
    let query = &view.state.settings_form.shortcut_query;
    let found: Vec<_> = catalogue()
        .filter(|action| is_found(view, action, query))
        .collect();
    let search = |text| SettingsCommand::SearchShortcuts(text).into();
    let changed = !view.state.settings.shortcut_overrides.is_empty();
    let reset = button(
        view.tokens(),
        ButtonLook::Quiet,
        words.settings_reset_keys(),
    )
    .on_click(SettingsCommand::ResetShortcuts.into())
    .disabled(!changed);
    let tools = vec![
        search_field(view, words.settings_search_keys(), query, search),
        reset,
    ];
    if found.is_empty() {
        let (title, advice) = (
            words.settings_no_keys_found(),
            words.settings_no_keys_found_hint(),
        );
        let nothing = empty(view, "keyboard", title, advice);
        return page(view, SettingsSection::Shortcuts, tools, [nothing]);
    }
    let groups = CATEGORIES.into_iter().filter_map(|category| {
        let rows = found.iter().filter(|action| action.category == category);
        let rows: Vec<_> = rows.map(|action| row_of(view, action)).collect();
        let group = Group::new(words.category(category)).rows(rows);
        (!group.is_empty()).then(|| group.element(view).key(("category", category as u64)))
    });
    page(view, SettingsSection::Shortcuts, tools, groups)
}

fn name(view: &View<'_>, action: &ActionDefinition) -> Words {
    view.words.action(action.label_key, action.number)
}

fn name_of(view: &View<'_>, id: &str) -> Words {
    action(id).map_or_else(Words::default, |action| name(view, action))
}

/// By its name, or by its keys as they are written on screen, with or without spaces.
fn is_found(view: &View<'_>, action: &ActionDefinition, query: &str) -> bool {
    let typed: String = query.split_whitespace().collect();
    if typed.is_empty() || match_text(query, &name(view, action)).is_some() {
        return true;
    }
    let typed = typed.to_lowercase();
    let platform = view.state.environment.platform;
    let keys = view.state.keymap.shortcuts_of(action.id).iter();
    let written = |keys: String| keys.to_lowercase().replace(' ', "").contains(&typed);
    keys.copied()
        .any(|keys| written(view.words.keys(keys, platform)) || written(keys.label(platform)))
}

fn row_of(view: &View<'_>, action: &'static ActionDefinition) -> Element {
    let recording = view.state.settings_form.recording;
    if let Some(recording) = recording.filter(|it| it.action == action.id) {
        return recorder(view, action, recording);
    }
    let tokens = &view.look.on_panel();
    let notice = notice(view, action.id).map(|words| {
        detail(tokens, words)
            .key("notice")
            .color(tokens.colors.warning)
    });
    let told = column()
        .grow(1.0)
        .basis(180.0)
        .min_width(0.0)
        .gap(2.0)
        .child(body(tokens, name(view, action)))
        .children(notice);
    let controls = row()
        .wrap()
        .justify(Justify::End)
        .max_width(percent(100.0))
        .gap(6.0)
        .children(undo(view, action))
        .children(remove(view, action))
        .child(keys(view, action));
    line()
        .key(("action", action.id.to_owned()))
        .min_height(44.0)
        .padding_y(6.0)
        .gap(6.0)
        .wrap()
        .justify(Justify::End)
        .hover_group()
        .child(told)
        .child(controls)
}

/// The keys, which are also the button that changes them.
fn keys(view: &View<'_>, action: &ActionDefinition) -> Element {
    let tokens = &view.look.on_panel();
    let colors = tokens.colors;
    let words = view.words;
    let platform = view.state.environment.platform;
    let shortcuts = view.state.keymap.shortcuts_of(action.id);
    let written: Vec<_> = {
        let shortcuts = shortcuts.iter().copied();
        shortcuts.map(|it| words.keys(it, platform)).collect()
    };
    let spoken = if written.is_empty() {
        words.settings_no_keys()
    } else {
        written.join(", ").into()
    };
    let caps = shortcuts.iter().map(|shortcut| {
        let caps = words.keycaps(*shortcut, platform).into_iter();
        row()
            .gap(3.0)
            .children(caps.map(|cap| shortcut_hint(tokens, cap)))
    });
    let nothing = written
        .is_empty()
        .then(|| detail(tokens, words.settings_no_keys()).single_line());
    // Several shortcuts may need several lines.
    let shown = row()
        .wrap()
        .justify(Justify::End)
        .min_width(0.0)
        .gap_x(12.0)
        .gap_y(3.0)
        .children(caps)
        .children(nothing);
    let button = row()
        .key("keys")
        .role(Role::Button)
        .label(words.settings_change_keys(&name(view, action)))
        .value(spoken)
        .tooltip(words.settings_change_keys_short())
        .max_width(percent(100.0))
        .min_height(28.0)
        .padding_x(8.0)
        .margin_right(-6.0)
        .radius(tokens.shapes.control_radius)
        .transition(motion::TOUCH)
        .when_hovered(move |s| s.fill(colors.hover))
        .when_pressed(move |s| s.fill(colors.pressed))
        .on_click(SettingsCommand::RecordShortcut(action.id).into())
        .child(shown);
    focus_ring(tokens, button)
}

/// Always there once the keys were changed: it is also what tells so.
fn undo(view: &View<'_>, action: &'static ActionDefinition) -> Option<Element> {
    let overrides = &view.state.settings.shortcut_overrides;
    overrides.contains_key(action.id).then(|| {
        icon_button(
            &view.look.on_panel(),
            "undo",
            view.words.settings_reset_one(),
        )
        .key("undo")
        .description(name(view, action))
        .color(view.tokens().colors.accent)
        .on_click(SettingsCommand::ResetShortcut(action.id).into())
        .presence(Presence::fade().scale(0.8), motion::ROWS)
    })
}

fn remove(view: &View<'_>, action: &'static ActionDefinition) -> Option<Element> {
    let has_keys = !view.state.keymap.shortcuts_of(action.id).is_empty();
    let tokens = &view.look.on_panel();
    has_keys.then(|| {
        let button = icon_button(tokens, "close", view.words.settings_remove_keys())
            .key("remove")
            .description(name(view, action))
            .on_click(SettingsCommand::RemoveShortcut(action.id).into());
        on_demand(tokens, button)
    })
}

/// Why the keys are not those one would expect.
fn notice(view: &View<'_>, id: &str) -> Option<Words> {
    let keymap = &view.state.keymap;
    let unusable = keymap.problems().iter().any(|problem| match problem {
        Problem::Malformed { action, .. } | Problem::Reserved { action, .. } => *action == id,
        Problem::UnknownAction(_) => false,
    });
    if unusable {
        return Some(view.words.settings_keys_unreadable());
    }
    let lost = keymap.conflicts().iter().find(|it| it.dropped == id)?;
    let platform = view.state.environment.platform;
    let keys = view.words.keys(lost.shortcut, platform);
    let owner = name_of(view, lost.kept);
    Some(view.words.settings_keys_lost(&keys, &owner))
}

/// Waits for the next keys, which the shell sends to the core.
fn recorder(view: &View<'_>, action: &ActionDefinition, recording: Recording) -> Element {
    let tokens = &view.look.on_panel();
    let colors = tokens.colors;
    let words = view.words;
    let refused = refusal(view, recording);
    let invitation = row()
        .shrink(0.0)
        .gap(8.0)
        .height(28.0)
        .padding_x(10.0)
        .margin_right(-6.0)
        .radius(tokens.shapes.control_radius)
        .border(1.5, colors.accent)
        .child(beacon(colors.accent))
        .child(body(tokens, words.settings_press_keys()).weight(500).live());
    let first = row()
        .gap(12.0)
        .min_height(32.0)
        .child(body(tokens, name(view, action)).fill_space())
        .child(detail(tokens, words.settings_keys_to_cancel()).shrink(0.0))
        .child(invitation);
    column()
        .key(("recorder", action.id.to_owned()))
        .padding_x(11.0)
        .padding_y(6.0)
        .radius(8.0)
        .fill(colors.accent.alpha(0.1))
        .on_press_outside(SettingsCommand::CancelRecording.into())
        .child(first)
        .children(refused)
        .enter(Presence::fade(), motion::FADE)
}

/// A light that breathes while the browser listens.
fn beacon(color: Color) -> Element {
    const PERIOD: f64 = 1_600.0;
    clockwork(move |now, area: Rect, scene| {
        let phase = (now % PERIOD / PERIOD * std::f64::consts::TAU).cos();
        let glow = 0.65 + 0.35 * phase as f32;
        scene.push(solstice_ui::scene::Command::Quad(
            solstice_ui::scene::Quad {
                rect: area,
                corners: Corners::all(area.width / 2.0),
                fill: color.alpha(glow).into(),
                border: None,
                shadow: None,
            },
        ));
    })
    .square(7.0)
    .shrink(0.0)
    .decorative()
}

/// Why the last keys were not taken, and what can be done about it.
fn refusal(view: &View<'_>, recording: Recording) -> Option<Element> {
    let tokens = &view.look.on_panel();
    let words = view.words;
    let keys = words.keys(recording.keys?, view.state.environment.platform);
    let (why, take) = match recording.problem? {
        RecordingProblem::Reserved => (words.settings_keys_reserved(&keys), None),
        RecordingProblem::TakenBy(owner) => {
            let take = button(tokens, ButtonLook::Plain, words.settings_keys_take())
                .margin_right(-6.0)
                .on_click(SettingsCommand::TakeShortcut.into());
            let owner = name_of(view, owner);
            (words.settings_keys_taken(&keys, &owner), Some(take))
        }
    };
    let color = tokens.colors.warning;
    let why = detail(tokens, why).color(color).live().fill_space();
    Some(
        row()
            .key("refusal")
            .min_height(34.0)
            .gap(8.0)
            .color(color)
            .child(icon("warning").square(15.0).shrink(0.0).decorative())
            .child(why)
            .children(take)
            .presence(Presence::fade().collapse(), motion::ROWS),
    )
}
