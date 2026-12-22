//! What is on or off.

use super::*;
use solstice_application::ports::system::SystemPreferences;

type Read = fn(&Settings) -> bool;

const SWITCHES: [(SettingsSection, &str, Read); 12] = [
    (
        SettingsSection::General,
        "Pick up where you left off",
        |s| s.restore_session,
    ),
    (SettingsSection::General, "Keep videos in sight", |s| {
        s.auto_mini_player
    }),
    (SettingsSection::Appearance, "Show the toolbar", |s| {
        s.show_toolbar
    }),
    (
        SettingsSection::Appearance,
        "Shorten the titles of tabs",
        |s| s.tidy_tab_titles,
    ),
    (SettingsSection::Appearance, "Reduce motion", |s| {
        s.reduce_motion
    }),
    (
        SettingsSection::Search,
        "Suggest searches as you type",
        |s| s.search_suggestions,
    ),
    (
        SettingsSection::Links,
        "Preview the links of pinned tabs",
        |s| s.preview_from_pinned,
    ),
    (SettingsSection::Privacy, "Block trackers", |s| {
        s.block_trackers
    }),
    (
        SettingsSection::Privacy,
        "Refuse cookies from other sites",
        |s| s.block_third_party_cookies,
    ),
    (SettingsSection::Privacy, "Prefer secure connections", |s| {
        s.https_first
    }),
    (
        SettingsSection::Privacy,
        "Tell sites not to sell your data",
        |s| s.global_privacy_control,
    ),
    (
        SettingsSection::Downloads,
        "Ask where to save each file",
        |s| s.ask_where_to_save,
    ),
];

fn switch(name: &str) -> Query {
    role(Role::Switch).named(name)
}

#[test]
fn a_switch_shows_its_setting_and_changes_nothing_else() {
    for (section, name, read) in SWITCHES {
        let mut screen = page(section);
        let before = settings(&screen).clone();
        for _ in 0..2 {
            let on = read(settings(&screen));
            assert_eq!(screen.find(switch(name)).checked, Some(on), "{name}");
            screen.click(switch(name));
            screen.settle();
            assert_eq!(read(settings(&screen)), !on, "{name}");
        }
        assert_eq!(*settings(&screen), before, "{name}");
    }
}

#[test]
fn a_switch_works_with_the_space_bar() {
    let mut screen = page(SettingsSection::Privacy);
    focus(&mut screen, &switch("Block trackers"));
    screen.press_key(Key::Space);
    assert!(!settings(&screen).block_trackers);
}

#[test]
fn motion_stays_reduced_when_the_system_asks_for_it() {
    let mut browser = settings_page(SettingsSection::Appearance);
    browser.arrange(|state| {
        state.system = SystemPreferences {
            reduced_motion: true,
            ..state.system.clone()
        };
    });
    let screen = shown(browser);
    let motion = screen.find(switch("Reduce motion"));
    assert_eq!((motion.checked, motion.disabled), (Some(true), true));
    let why = motion.description.unwrap_or_default();
    assert_eq!(why, "Your system already asks for it.");
}

#[test]
fn an_engine_without_suggestions_has_nothing_to_turn_on() {
    let mut browser = settings_page(SettingsSection::Search);
    browser.arrange(|state| {
        for engine in &mut state.settings.search_engines {
            engine.suggest_url = None;
        }
    });
    let screen = shown(browser);
    let suggestions = screen.find(switch("Suggest searches as you type"));
    assert_eq!(
        (suggestions.checked, suggestions.disabled),
        (Some(false), true)
    );
}
