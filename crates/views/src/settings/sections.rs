//! The sections of the settings, as listed beside the one on screen.

use crate::library::side::{Section, Side};
use crate::view::View;
use solstice_application::features::settings::SettingsCommand;
use solstice_application::internal_page::SettingsSection;
use std::borrow::Cow;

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

pub(super) fn side(view: &View<'_>, current: SettingsSection, is_narrow: bool) -> Side {
    let sections = SettingsSection::ALL.map(|section| Section {
        name: name(view, section),
        picto: picto(section),
        open: SettingsCommand::Open(section).into(),
        count: None,
    });
    Side {
        title: view.words.settings_page(),
        label: view.words.settings_sections(),
        sections: sections.into(),
        current: current as usize,
        is_narrow,
    }
}
