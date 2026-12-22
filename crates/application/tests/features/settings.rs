//! Preferences, search engines and shortcuts.

#![expect(
    clippy::expect_used,
    clippy::unwrap_used,
    reason = "a test that goes wrong should stop at once"
)]

mod engines;
mod forms;
mod shortcuts;
mod values;

use solstice_application::features::settings::SettingsCommand;
use solstice_application::internal_page::SettingsSection;
use solstice_domain::settings::Settings;
use solstice_testkit::browser::Browser;

/// Changes the settings as a control of the page does.
fn change(browser: &mut Browser, change: impl FnOnce(&mut Settings)) {
    let mut settings = (*browser.state().settings).clone();
    change(&mut settings);
    browser.send(SettingsCommand::Replace(Box::new(settings)));
}

fn settings(browser: &Browser) -> &Settings {
    &browser.state().settings
}
