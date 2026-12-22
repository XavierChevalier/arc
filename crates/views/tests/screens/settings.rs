//! The settings page: the list of its sections, then each of them.

mod shots;

use crate::support::{Screen, crop, picture, screen};
use solstice_application::features::settings::SettingsCommand;
use solstice_application::internal_page::SettingsSection;
use solstice_testkit::browser::Browser;

pub(crate) fn settings_page(section: SettingsSection) -> Browser {
    let mut browser = Browser::new();
    browser.send(SettingsCommand::Open(section));
    browser
}
