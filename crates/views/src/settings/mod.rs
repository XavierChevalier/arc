//! The settings page: a list of sections at the side, and a column to read and to change.
//!
//! Each section gathers its settings with [`parts`]. Switches and choices send the whole settings
//! back with one thing changed; what needs several fields is a form, kept by the core.


mod about;
mod appearance;
mod clearing;
mod downloads;
mod engine_form;
mod general;
pub(crate) mod import;
mod links;
mod order;
mod parts;
mod passwords;
mod privacy;
mod profiles;
mod rule_form;
mod rules;
mod search;
mod sections;
mod shortcuts;
mod sketch;
mod spaces;

pub(crate) use parts::change;

use crate::Element;
use crate::library::parts::pane_width;
use crate::view::View;
use solstice_application::internal_page::{InternalPage, SettingsSection};
use solstice_ui::prelude::*;

/// Under this width, the names of the sections leave their place to the settings.
const ROOM_FOR_NAMES: f32 = 680.0;

pub(crate) fn view(view: &View<'_>, section: SettingsSection) -> Element {
    let content = match section {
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
    };
    let is_narrow = pane_width(view, InternalPage::Settings(section)) < ROOM_FOR_NAMES;
    let content = column()
        .key(("section", section as u64))
        .fill_space()
        .full_height()
        .child(content)
        .enter(Presence::fade().slide(0.0, 8.0), motion::PANELS);
    row()
        .full()
        .align(Align::Stretch)
        .fill(view.tokens().colors.panel)
        .child(sections::view(view, section, is_narrow))
        .child(content)
}

/// What sites may learn. The welcome page asks too.
pub(crate) fn protections(view: &View<'_>) -> Element {
    privacy::on_sites(view).element(view)
}
