//! The settings page.

mod about;
mod appearance;
mod downloads;
mod general;
mod import;
mod links;
mod passwords;
mod privacy;
mod search;
mod shortcuts;
mod spaces;

use crate::Element;
use crate::view::View;
use solstice_application::internal_page::SettingsSection;

pub(crate) fn view(view: &View<'_>, section: SettingsSection) -> Element {
    match section {
        SettingsSection::General => general::view(view),
        SettingsSection::Appearance => appearance::view(view),
        SettingsSection::Spaces => spaces::view(view),
        SettingsSection::Search => search::view(view),
        SettingsSection::Links => links::view(view),
        SettingsSection::Shortcuts => shortcuts::view(view),
        SettingsSection::Privacy => privacy::view(view),
        SettingsSection::Passwords => passwords::view(view),
        SettingsSection::Downloads => downloads::view(view),
        SettingsSection::Import => import::view(view),
        SettingsSection::About => about::view(view),
    }
}
