//! What is chosen among several things: General, Appearance, Downloads.

use super::*;
use solstice_application::effect::SystemRequest;
use solstice_application::ports::system::DefaultBrowser;
use solstice_domain::settings::{LanguagePreference, SidebarSide};
use solstice_domain::theme::Appearance;
use solstice_domain::workspace::ArchiveAfter;

#[test]
fn the_language_changes_at_once() {
    let mut screen = page(SettingsSection::General);
    choose(&mut screen, "Language", "Français");
    assert_eq!(settings(&screen).language, LanguagePreference::French);
    assert!(screen.exists(role(Role::Heading).named("Général")));
}

#[test]
fn unused_tabs_are_put_away_after_the_delay_of_the_profile() {
    let mut screen = page(SettingsSection::General);
    choose(&mut screen, "Put unused tabs away", "After 7 days");
    let profile = &screen.state().state().workspace.profiles()[0];
    assert_eq!(profile.archive_after, ArchiveAfter::SevenDays);
}

#[test]
fn pages_rest_after_a_delay_or_never() {
    let mut screen = page(SettingsSection::General);
    for (choice, minutes) in [
        ("After 15 minutes", 15),
        ("After 1 day", 1_440),
        ("Never", 0),
    ] {
        choose(&mut screen, "Save memory", choice);
        assert_eq!(settings(&screen).discard_after_minutes, minutes);
    }
}

#[test]
fn a_delay_written_by_hand_is_shown_with_the_others() {
    let mut browser = settings_page(SettingsSection::General);
    browser.arrange(|state| state.settings.discard_after_minutes = 47);
    let screen = shown(browser);
    let delay = screen.find(role(Role::ComboBox).named("Save memory"));
    assert_eq!(delay.value.as_deref(), Some("After 47 minutes"));
}

#[test]
fn the_browser_offers_to_be_the_default_one_until_it_is() {
    let mut browser = settings_page(SettingsSection::General);
    browser.arrange(|state| state.default_browser = DefaultBrowser::No);
    browser.take_system_requests();
    let mut screen = shown(browser);
    screen.click(button("Make it the default"));
    let mut asked = Vec::new();
    screen.set(|browser| {
        asked = browser.take_system_requests();
        browser.arrange(|state| state.default_browser = DefaultBrowser::Yes);
    });
    assert_eq!(asked, [SystemRequest::BecomeDefaultBrowser]);
    screen.settle();
    assert!(is_said(&screen, "Solstice is your default browser"));
    assert!(!screen.exists(button("Make it the default")));
}

#[test]
fn the_light_is_chosen_from_its_picture() {
    let mut screen = page(SettingsSection::Appearance);
    let light = |name: &str| {
        let lights = role(Role::RadioGroup).named("Light");
        role(Role::RadioButton).named(name).within(lights)
    };
    screen.click(light("Dark"));
    screen.settle();
    assert_eq!(settings(&screen).appearance, Appearance::Dark);
    assert_eq!(screen.find(light("Dark")).checked, Some(true));
}

#[test]
fn arrows_go_from_a_light_to_the_next() {
    let mut browser = settings_page(SettingsSection::Appearance);
    browser.arrange(|state| state.settings.appearance = Appearance::Dark);
    let mut screen = shown(browser);
    let dark = role(Role::RadioButton).named("Dark");
    focus(&mut screen, &dark);
    screen.press_key(Key::ArrowLeft);
    assert_eq!(settings(&screen).appearance, Appearance::Light);
}

#[test]
fn the_sidebar_changes_sides() {
    let mut screen = page(SettingsSection::Appearance);
    let side = role(Role::RadioGroup).named("Sidebar");
    screen.click(role(Role::RadioButton).named("On the right").within(side));
    assert_eq!(settings(&screen).sidebar_side, SidebarSide::Right);
}

#[test]
fn a_chosen_folder_can_be_left_for_the_usual_one() {
    let mut browser = settings_page(SettingsSection::Downloads);
    browser.arrange(|state| {
        let home = std::path::PathBuf::from("/home/ada");
        state.settings.download_directory = Some(home.join("Papers"));
        state.environment.home = Some(home);
    });
    let mut screen = shown(browser);
    assert!(is_said(&screen, "~/Papers"));
    screen.click(button("Back to the usual folder"));
    screen.settle();
    assert_eq!(settings(&screen).download_directory, None);
    assert!(!screen.exists(button("Back to the usual folder")));
}

#[test]
fn the_folder_of_downloads_is_chosen_in_a_dialog_of_the_system() {
    let mut screen = page(SettingsSection::Downloads);
    screen.take_messages();
    screen.click(button("Change…"));
    let choose = SettingsCommand::ChooseDownloadDirectory.into();
    assert_eq!(screen.messages(), [choose]);
}
