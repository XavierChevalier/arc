//! Privacy, and what the browser says of itself.

use super::*;
use solstice_application::features::library::{Clearing, HistoryCommand};
use solstice_application::features::tabs::TabCommand;
use solstice_application::features::windows::WindowCommand;
use solstice_domain::library::TimeRange;
use solstice_domain::page::Disposition;

fn exceptions(screen: &Screen) -> &[String] {
    &settings(screen).tracker_exceptions
}

#[test]
fn a_site_is_left_out_of_the_blocking_then_blocked_again() {
    let mut screen = page(SettingsSection::Privacy);
    fill(
        &mut screen,
        "Name of the site",
        "https://journal.example/today",
    );
    screen.press_key(Key::Enter);
    screen.settle();
    assert_eq!(exceptions(&screen), ["journal.example"]);
    screen.click(button("Block trackers on journal.example again"));
    screen.settle();
    assert!(exceptions(&screen).is_empty());
}

#[test]
fn what_is_not_a_site_is_refused_with_a_reason() {
    let mut screen = page(SettingsSection::Privacy);
    assert!(screen.find(button("Add")).disabled);
    fill(&mut screen, "Name of the site", "two words");
    screen.click(button("Add"));
    screen.settle();
    assert!(is_said(&screen, "This is not the name of a site."));
    assert!(exceptions(&screen).is_empty());
}

#[test]
fn exceptions_only_show_while_trackers_are_blocked() {
    let mut screen = page(SettingsSection::Privacy);
    assert!(screen.exists(field("Name of the site")));
    screen.click(role(Role::Switch).named("Block trackers"));
    screen.settle();
    assert!(!screen.exists(field("Name of the site")));
}

#[test]
fn only_what_is_ticked_is_cleared_since_the_chosen_time() {
    let mut screen = page(SettingsSection::Privacy);
    choose(&mut screen, "Period", "The last 7 days");
    screen.click(role(Role::CheckBox).named("Cookies and data of sites"));
    screen.click(role(Role::CheckBox).named("Files kept to go faster"));
    screen.settle();
    screen.take_messages();
    screen.click(button("Clear…"));
    let wanted = Clearing {
        range: TimeRange::LastWeek,
        history: true,
        site_data: true,
        cache: false,
    };
    assert_eq!(screen.messages(), [HistoryCommand::Clear(wanted).into()]);
}

#[test]
fn there_is_nothing_to_clear_when_nothing_is_ticked() {
    let mut screen = page(SettingsSection::Privacy);
    screen.click(role(Role::CheckBox).named("History"));
    screen.click(role(Role::CheckBox).named("Files kept to go faster"));
    assert!(screen.find(button("Clear…")).disabled);
}

#[test]
fn a_private_window_has_nothing_to_clear() {
    let mut browser = Browser::new();
    browser.send(WindowCommand::NewPrivate);
    browser.send(SettingsCommand::Open(SettingsSection::Privacy));
    let screen = shown(browser);
    assert!(is_said(&screen, "A private window forgets everything"));
    assert!(!screen.exists(button("Clear…")));
}

/// Whether the browser says that it contacts this site.
fn contacts(screen: &Screen, site: &str) -> bool {
    let site = screen.find(button(site));
    site.value.as_deref() == Some("On")
}

#[test]
fn the_browser_only_says_that_it_contacts_what_the_settings_allow() {
    let mut browser = settings_page(SettingsSection::About);
    browser.arrange(|state| {
        state.settings.block_trackers = true;
        state.settings.search_suggestions = false;
    });
    let screen = shown(browser);
    assert!(contacts(&screen, "easylist.to"));
    assert!(!contacts(&screen, "duckduckgo.com"));
}

#[test]
fn what_is_contacted_leads_to_its_setting() {
    let mut screen = page(SettingsSection::About);
    screen.take_messages();
    screen.click(button("easylist.to"));
    let section = SettingsCommand::Open(SettingsSection::Privacy);
    assert_eq!(screen.messages(), [section.into()]);
}

#[test]
fn the_versions_and_the_work_of_others_are_told() {
    let mut screen = page(SettingsSection::About);
    assert!(is_said(&screen, "Version 0.0.0"));
    assert!(is_said(&screen, "Chromium 100.0.0.0"));
    screen.take_messages();
    screen.click(role(Role::Link).named("adblock-rust"));
    let messages = screen.messages();
    let opened = matches!(
        messages,
        [solstice_application::Command::Tab(TabCommand::Open {
            disposition: Disposition::NewTab,
            ..
        })]
    );
    assert!(opened, "{messages:?}");
}
