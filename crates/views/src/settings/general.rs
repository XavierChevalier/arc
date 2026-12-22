//! Default browser, language, what happens at the start and to the tabs left alone.

use super::parts::{Group, change, line, page, setting, switch_row, words};
use crate::Element;
use crate::view::View;
use solstice_application::features::settings::SettingsCommand;
use solstice_application::features::spaces::ProfileCommand;
use solstice_application::internal_page::SettingsSection;
use solstice_application::ports::system::DefaultBrowser;
use solstice_domain::settings::LanguagePreference;
use solstice_domain::workspace::{ArchiveAfter, Profile};
use solstice_ui::controls::{ButtonLook, button, select};
use solstice_ui::prelude::*;

/// In minutes. 0 keeps every page.
const RESTS: [u32; 9] = [5, 15, 30, 60, 120, 240, 720, 1_440, 0];

pub(super) const ARCHIVE_DELAYS: [ArchiveAfter; 5] = [
    ArchiveAfter::TwelveHours,
    ArchiveAfter::OneDay,
    ArchiveAfter::SevenDays,
    ArchiveAfter::ThirtyDays,
    ArchiveAfter::Never,
];

pub(super) fn view(view: &View<'_>) -> Element {
    let words = view.words;
    let settings = &view.state.settings;
    let start = Group::new(words.settings_language_and_start())
        .row(language(view))
        .row(switch_row(
            view,
            words.settings_restore(),
            words.settings_restore_hint(),
            settings.restore_session,
            change(view, |s| s.restore_session = !s.restore_session),
        ));
    let tabs = Group::new(words.settings_tabs_and_pages())
        .rows(archive(view))
        .row(rest(view))
        .row(switch_row(
            view,
            words.settings_mini_player(),
            words.settings_mini_player_hint(),
            settings.auto_mini_player,
            change(view, |s| s.auto_mini_player = !s.auto_mini_player),
        ));
    let groups = [Group::untitled().row(default_browser(view)), start, tabs];
    let groups = groups.map(|group| group.element(view));
    page(view, SettingsSection::General, Vec::new(), groups)
}

fn default_browser(view: &View<'_>) -> Element {
    let tokens = &view.look.on_panel();
    let colors = tokens.colors;
    let texts = view.words;
    let ours = view.state.default_browser;
    let (title, hint) = match ours {
        DefaultBrowser::Yes => (
            texts.settings_is_default(),
            texts.settings_is_default_hint(),
        ),
        DefaultBrowser::No => (
            texts.settings_not_default(),
            texts.settings_not_default_hint(),
        ),
        DefaultBrowser::Unknown => (
            texts.settings_unknown_default(),
            texts.settings_unknown_default_hint(),
        ),
    };
    let is_ours = ours == DefaultBrowser::Yes;
    let (picto, ink) = if is_ours {
        ("check", colors.success)
    } else {
        ("globe", colors.text_muted)
    };
    let mark = row()
        .square(34.0)
        .shrink(0.0)
        .centered()
        .radius(17.0)
        .fill(ink.alpha(0.14))
        .color(ink)
        .transition(motion::TOUCH)
        .child(icon(picto).square(18.0))
        .decorative();
    let become_default = (!is_ours).then(|| {
        button(tokens, ButtonLook::Primary, texts.settings_make_default())
            .key("become")
            .on_click(SettingsCommand::MakeDefaultBrowser.into())
            .presence(Presence::fade().scale(0.9), motion::ROWS)
    });
    let told = row()
        .grow(1.0)
        .basis(280.0)
        .gap(12.0)
        .child(mark)
        .child(words(tokens, title, Some(hint)).fill_space());
    line().wrap().child(told).children(become_default)
}

fn language(view: &View<'_>) -> Element {
    let words = view.words;
    let choices = [
        (LanguagePreference::System, words.settings_language_system()),
        (
            LanguagePreference::English,
            words.settings_language_english(),
        ),
        (LanguagePreference::French, words.settings_language_french()),
    ];
    let current = view.state.settings.language;
    let chosen = choices
        .iter()
        .position(|(language, _)| *language == current);
    let choices =
        choices.map(|(language, name)| (name, change(view, move |s| s.language = language)));
    let title = words.settings_language();
    let control = select(&view.look.on_panel(), title.clone(), choices, chosen, "");
    setting(view, title, Some(words.settings_language_hint()), control)
}

/// The delay belongs to a profile: here, that of the window.
fn archive(view: &View<'_>) -> Option<Element> {
    let words = view.words;
    let workspace = &view.state.workspace;
    let profile = workspace.profile(view.state.active_profile(view.window)?)?;
    let hint = if workspace.profiles().len() > 1 {
        words.settings_archive_hint_in(&profile.name)
    } else {
        words.settings_archive_hint()
    };
    let title = words.settings_archive();
    let control = archive_delay(view, title.clone(), profile);
    Some(setting(view, title, Some(hint), control))
}

pub(super) fn archive_delay(
    view: &View<'_>,
    label: impl Into<super::parts::Words>,
    profile: &Profile,
) -> Element {
    let chosen = ARCHIVE_DELAYS
        .iter()
        .position(|delay| *delay == profile.archive_after);
    let choices = ARCHIVE_DELAYS.map(|after| {
        let profile = profile.id;
        let command = ProfileCommand::SetArchiveAfter { profile, after };
        (view.words.archive_after(after), command.into())
    });
    select(&view.look.on_panel(), label, choices, chosen, "")
}

fn rest(view: &View<'_>) -> Element {
    let words = view.words;
    let current = view.state.settings.discard_after_minutes;
    let mut delays = RESTS.to_vec();
    if !delays.contains(&current) {
        // Written in the file by hand.
        delays.push(current);
        delays.sort_by_key(|minutes| if *minutes == 0 { u32::MAX } else { *minutes });
    }
    let chosen = delays.iter().position(|minutes| *minutes == current);
    let choices = delays.into_iter().map(|minutes| {
        let name = match minutes {
            0 => words.settings_never(),
            _ => words.after_minutes(minutes),
        };
        (
            name,
            change(view, move |s| s.discard_after_minutes = minutes),
        )
    });
    let title = words.settings_discard();
    let control = select(&view.look.on_panel(), title.clone(), choices, chosen, "");
    setting(view, title, Some(words.settings_discard_hint()), control)
}
