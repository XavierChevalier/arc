//! The menus at the top of the screen on macOS.

#![allow(clippy::panic, reason = "a helper that fails fails its test")]

use crate::sidebar::furnished::Home;
use solstice_application::features::actions;
use solstice_application::ports::engine::EditCommand;
use solstice_application::ports::system::{Menu, MenuEntry, MenuRole, SystemItem};
use solstice_domain::settings::LanguagePreference;
use solstice_domain::shortcuts::{Keymap, Shortcut, catalogue, ids};
use solstice_testkit::browser::Browser;
use solstice_views::menu_bar;
use std::collections::BTreeSet;

/// An entry that runs an action.
#[derive(Clone, Debug)]
struct Entry {
    id: String,
    label: String,
    shortcut: Option<Shortcut>,
    enabled: bool,
    checked: Option<bool>,
}

fn collect(menu: &Menu, found: &mut Vec<Entry>) {
    for entry in &menu.entries {
        match entry {
            MenuEntry::Action {
                id,
                label,
                shortcut,
                enabled,
                checked,
            } => found.push(Entry {
                id: id.clone(),
                label: label.clone(),
                shortcut: *shortcut,
                enabled: *enabled,
                checked: *checked,
            }),
            MenuEntry::Submenu(menu) => collect(menu, found),
            MenuEntry::System { .. } | MenuEntry::Separator => {}
        }
    }
}

fn entries(browser: &Browser) -> Vec<Entry> {
    let mut found = Vec::new();
    for menu in menu_bar(browser.state()) {
        collect(&menu, &mut found);
    }
    found
}

fn entry(browser: &Browser, id: &str) -> Entry {
    let found = entries(browser).into_iter().find(|entry| entry.id == id);
    found.unwrap_or_else(|| panic!("no entry runs {id}"))
}

#[test]
fn every_action_is_in_the_menus_once() {
    let browser = Browser::new();
    let mut seen = BTreeSet::new();
    for entry in entries(&browser) {
        assert!(seen.insert(entry.id.clone()), "{} appears twice", entry.id);
    }
    // Spaces that do not exist have no entry.
    let space = |id: &str| ids::GO_TO_SPACE.contains(&id);
    let missing: Vec<_> = catalogue()
        .map(|action| action.id)
        .filter(|id| !space(id) && !seen.contains(*id))
        .collect();
    assert_eq!(missing, Vec::<&str>::new());
}

#[test]
fn entries_show_the_shortcuts_chosen_by_the_user() {
    let mut browser = Browser::new();
    assert_ne!(entry(&browser, ids::NEW_TAB).shortcut, None);
    let platform = browser.state().environment.platform;
    let mine = Shortcut::parse_all("Ctrl+Alt+J", platform).unwrap()[0];
    browser.arrange(|state| {
        state.keymap = Keymap::new(
            platform,
            &[(ids::NEW_TAB.to_owned(), "Ctrl+Alt+J".to_owned())].into(),
        );
    });
    assert_eq!(entry(&browser, ids::NEW_TAB).shortcut, Some(mine));
}

#[test]
fn entries_are_disabled_when_their_action_is_not_available() {
    let browser = Browser::new();
    for entry in entries(&browser) {
        let available = actions::is_available(browser.state(), browser.window(), &entry.id);
        assert_eq!(entry.enabled, available, "{}", entry.id);
    }
}

#[test]
fn without_a_window_only_what_can_open_one_or_quit_is_enabled() {
    let mut browser = Browser::new();
    browser.arrange(|state| {
        state.windows.clear();
        state.focus_order.clear();
    });
    for entry in entries(&browser) {
        let available = actions::is_available_without_window(&entry.id);
        assert_eq!(entry.enabled, available, "{}", entry.id);
    }
    assert!(entry(&browser, ids::NEW_WINDOW).enabled);
    assert!(!entry(&browser, ids::CLOSE_TAB).enabled);
}

#[test]
fn the_spaces_are_listed_by_name_with_a_tick_on_the_open_one() {
    let mut home = Home::new();
    home.add_space("Garden", "leaf", "after-rain");
    let browser = home.browser();
    let first = entry(&browser, ids::GO_TO_SPACE[0]);
    let second = entry(&browser, ids::GO_TO_SPACE[1]);
    assert_eq!(first.checked, Some(true));
    assert_eq!(
        (second.label.as_str(), second.checked),
        ("Garden", Some(false))
    );
}

#[test]
fn the_sidebar_and_the_toolbar_have_a_tick_while_they_are_there() {
    let mut browser = Browser::new();
    let before = entry(&browser, ids::TOGGLE_SIDEBAR).checked;
    browser.arrange(|state| {
        for window in state.windows.values_mut() {
            window.sidebar.docked = !window.sidebar.docked;
        }
    });
    let after = entry(&browser, ids::TOGGLE_SIDEBAR).checked;
    assert_eq!(after, before.map(|docked| !docked));
    assert_eq!(
        entry(&browser, ids::TOGGLE_TOOLBAR).checked,
        Some(browser.state().settings.show_toolbar)
    );
}

#[test]
fn the_application_comes_first_and_the_system_knows_its_menus() {
    let browser = Browser::new();
    let menus = menu_bar(browser.state());
    assert_eq!(menus[0].title, "Solstice");
    let role = |role| menus.iter().filter(|menu| menu.role == role).count();
    assert_eq!((role(MenuRole::Windows), role(MenuRole::Help)), (1, 1));
}

#[test]
fn menus_speak_the_language_of_the_interface() {
    let mut browser = Browser::new();
    browser.arrange(|state| state.settings.language = LanguagePreference::French);
    let titles: Vec<_> = menu_bar(browser.state())
        .into_iter()
        .map(|menu| menu.title)
        .collect();
    assert!(titles.contains(&"Fichier".to_owned()), "{titles:?}");
    assert_eq!(entry(&browser, ids::NEW_TAB).label, "Nouvel onglet");
}

#[test]
fn a_text_can_be_edited_from_the_menus() {
    let mut browser = Browser::new();
    browser.arrange(|state| state.settings.language = LanguagePreference::French);
    let menus = menu_bar(browser.state());
    let editing: Vec<_> = menus
        .iter()
        .flat_map(|menu| &menu.entries)
        .filter_map(|entry| match entry {
            MenuEntry::System {
                item: SystemItem::Edit(command),
                label,
            } => Some((*command, label.as_str())),
            _ => None,
        })
        .collect();
    let expected = [
        (EditCommand::Undo, "Annuler"),
        (EditCommand::Redo, "Rétablir"),
        (EditCommand::Cut, "Couper"),
        (EditCommand::Copy, "Copier"),
        (EditCommand::Paste, "Coller"),
        (EditCommand::PasteAsPlainText, "Coller sans mise en forme"),
        (EditCommand::SelectAll, "Tout sélectionner"),
    ];
    assert_eq!(editing, expected);
}
