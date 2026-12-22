//! The sections, compared with reference pictures.

use super::links::with_rules;
use super::permissions::answered;
use super::spaces::furnished;
use super::*;
use crate::library::{at_night, card, in_french};
use solstice_application::features::routing::RoutingCommand;
use solstice_application::features::splits::SplitCommand;
use solstice_application::ports::system::DefaultBrowser;
use solstice_domain::ids::SpaceId;
use solstice_domain::routing::{MatchKind, RouteTarget};
use solstice_domain::settings::EngineDraft;
use solstice_domain::shortcuts::{self, KeyPress, Platform, ids};
use solstice_domain::workspace::{SpaceUpdate, SplitSide};
use solstice_testkit::golden::assert_golden;

fn assert_looks(name: &str, browser: Browser) {
    assert_golden(&format!("screens/settings-{name}"), &card(browser, 1.0));
}

fn at_night_in_french(mut browser: Browser) -> Browser {
    at_night(&mut browser);
    in_french(&mut browser);
    browser
}

#[test]
fn general() {
    let mut browser = settings_page(SettingsSection::General);
    browser.arrange(|state| state.default_browser = DefaultBrowser::No);
    assert_looks("general", browser);
}

#[test]
fn appearance_at_night() {
    let browser = settings_page(SettingsSection::Appearance);
    assert_looks("appearance-night", at_night_in_french(browser));
}

#[test]
fn spaces_with_long_names() {
    let mut browser = furnished();
    browser.arrange(|state| {
        let [first, second] = [0, 1].map(|rank| state.workspace.spaces()[rank].id);
        let long = "Everything about the house by the sea, its garden, its boat and its bills";
        let named = [(first, long), (second, "Atelier")];
        for (space, name) in named {
            let update = SpaceUpdate {
                name: Some(name.into()),
                ..SpaceUpdate::default()
            };
            state.workspace.update_space(space, update).unwrap();
        }
    });
    assert_looks("spaces", browser);
}

#[test]
fn a_mistake_in_the_form_of_an_engine() {
    let mut browser = settings_page(SettingsSection::Search);
    browser.send(SettingsCommand::EditEngine(None));
    browser.send(SettingsCommand::DraftEngine(EngineDraft {
        name: "Catalogue".into(),
        keyword: "w".into(),
        ..EngineDraft::default()
    }));
    browser.send(SettingsCommand::SaveEngine);
    assert_looks("engine-form-night", at_night_in_french(browser));
}

#[test]
fn rules_for_links() {
    let mut browser = with_rules(&["docs.example.com"]);
    let long = r"^https://.+\.example\.com/a/path/that/goes/on/and/on/until/nobody/can/read/it$";
    for (kind, pattern, target) in [
        (MatchKind::Contains, "/meetings/", RouteTarget::ActiveSpace),
        (MatchKind::Regex, long, RouteTarget::MiniWindow),
        (
            MatchKind::Host,
            "old.example",
            RouteTarget::Space(SpaceId(9_999)),
        ),
    ] {
        let pattern = pattern.into();
        browser.send(RoutingCommand::Add {
            kind,
            pattern,
            target,
        });
    }
    browser.arrange(|state| state.rules[1].enabled = false);
    in_french(&mut browser);
    assert_looks("links", browser);
}

#[test]
fn a_shortcut_that_is_taken() {
    let mut browser = settings_page(SettingsSection::Shortcuts);
    // The light that breathes stands still.
    browser.arrange(|state| state.settings.reduce_motion = true);
    browser.send(SettingsCommand::RemoveShortcut(ids::REOPEN_TAB));
    browser.send(SettingsCommand::RecordShortcut(ids::CLOSE_TAB));
    browser.send(SettingsCommand::KeysPressed(KeyPress {
        modifiers: shortcuts::Modifiers::primary(Platform::Linux),
        key: shortcuts::Key::Char('T'),
        base: None,
    }));
    assert_looks("shortcuts", browser);
}

#[test]
fn privacy() {
    let mut browser = settings_page(SettingsSection::Privacy);
    browser.arrange(|state| {
        state.settings.tracker_exceptions = vec!["journal.example".into()];
    });
    assert_looks("privacy", browser);
}

/// Two sites, one of which was asked twice.
#[test]
fn the_answers_given_to_sites() {
    let mut browser = answered();
    // Without the exceptions there is room to see them.
    browser.arrange(|state| state.settings.block_trackers = false);
    assert_looks("permissions", browser);
}

#[test]
fn about_at_night() {
    let browser = settings_page(SettingsSection::About);
    assert_looks("about-night", at_night_in_french(browser));
}

/// Two pages side by side: the settings have little room left.
#[test]
fn a_narrow_pane() {
    let mut browser = settings_page(SettingsSection::Links);
    let settings = browser.active_tab().unwrap();
    let other = browser.open("https://example.com/");
    browser.send(SplitCommand::With {
        target: settings.into(),
        tab: other,
        side: SplitSide::Right,
    });
    browser.send(SettingsCommand::EditRule(None));
    assert_looks("narrow", browser);
}
