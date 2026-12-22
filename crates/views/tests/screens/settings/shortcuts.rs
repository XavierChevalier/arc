//! Keys and the actions they run.

use super::*;
use solstice_application::ports::vocabulary::Language;
use solstice_domain::settings::LanguagePreference;
use solstice_domain::shortcuts::{self, KeyPress, Platform, ids};
use solstice_views::Words;

/// Something moves while the browser listens: such a screen never rests.
const A_MOMENT: f64 = 500.0;

fn labels(screen: &Screen, action: &str) -> Vec<String> {
    let keymap = &screen.state().state().keymap;
    let shortcuts = keymap.shortcuts_of(action).iter();
    shortcuts.map(|it| it.label(Platform::Linux)).collect()
}

/// As the shell does while a shortcut is recorded.
fn press(screen: &mut Screen, key: char) {
    let press = KeyPress {
        modifiers: shortcuts::Modifiers::primary(Platform::Linux),
        key: shortcuts::Key::Char(key),
        base: None,
    };
    screen.set(|browser| browser.send(SettingsCommand::KeysPressed(press)));
    screen.advance(A_MOMENT);
}

fn change(action: &str) -> Query {
    button(format!("Change the keys of “{action}”"))
}

#[test]
fn an_action_receives_the_next_keys_pressed() {
    let mut screen = page(SettingsSection::Shortcuts);
    let row = screen.find(change("Close tab"));
    assert_eq!(row.value.as_deref(), Some("Ctrl+W"));
    screen.click(change("Close tab"));
    screen.advance(A_MOMENT);
    assert!(is_said(&screen, "Press the new keys"));
    press(&mut screen, 'B');
    screen.settle();
    assert_eq!(labels(&screen, ids::CLOSE_TAB), ["Ctrl+B"]);
    let row = screen.find(change("Close tab"));
    assert_eq!(row.value.as_deref(), Some("Ctrl+B"));
}

#[test]
fn keys_that_are_taken_can_be_used_anyway() {
    let mut screen = page(SettingsSection::Shortcuts);
    screen.click(change("Close tab"));
    screen.advance(A_MOMENT);
    press(&mut screen, 'T');
    assert!(is_said(&screen, "Ctrl+T already does “New tab”."));
    screen.click(button("Use here instead"));
    screen.settle();
    assert_eq!(labels(&screen, ids::CLOSE_TAB), ["Ctrl+T"]);
    assert!(labels(&screen, ids::NEW_TAB).is_empty());
}

#[test]
fn keys_of_the_system_are_refused_with_a_reason() {
    let mut screen = page(SettingsSection::Shortcuts);
    screen.click(change("Close tab"));
    screen.advance(A_MOMENT);
    press(&mut screen, 'C');
    assert!(is_said(&screen, "Ctrl+C is already used"));
    assert!(!screen.exists(button("Use here instead")));
}

#[test]
fn a_click_elsewhere_gives_up() {
    let mut screen = page(SettingsSection::Shortcuts);
    screen.click(change("Close tab"));
    screen.advance(A_MOMENT);
    screen.click(role(Role::Heading).named("Tabs"));
    screen.settle();
    assert!(!is_said(&screen, "Press the new keys"));
    assert_eq!(labels(&screen, ids::CLOSE_TAB), ["Ctrl+W"]);
}

#[test]
fn an_action_can_lose_its_keys_and_have_them_back() {
    let mut screen = page(SettingsSection::Shortcuts);
    let about = |screen: &Screen, name: &str| {
        let same_name = screen.find_all(button(name)).into_iter();
        let mut ours = same_name.filter(|it| it.description.as_deref() == Some("Close tab"));
        ours.next().map(|it| it.bounds.center())
    };
    screen.hover(change("Close tab"));
    screen.settle();
    let [x, y] = about(&screen, "Remove the keys").unwrap();
    screen.click_at(x, y);
    screen.settle();
    assert!(labels(&screen, ids::CLOSE_TAB).is_empty());
    let [x, y] = about(&screen, "Back to the usual keys").unwrap();
    screen.click_at(x, y);
    screen.settle();
    assert_eq!(labels(&screen, ids::CLOSE_TAB), ["Ctrl+W"]);
    assert_eq!(about(&screen, "Back to the usual keys"), None);
}

#[test]
fn everything_can_be_put_back_at_once() {
    let mut screen = page(SettingsSection::Shortcuts);
    assert!(screen.find(button("Reset all")).disabled);
    for action in [ids::CLOSE_TAB, ids::NEW_TAB] {
        screen.set(|browser| browser.send(SettingsCommand::RemoveShortcut(action)));
    }
    screen.settle();
    screen.click(button("Reset all"));
    assert!(settings(&screen).shortcut_overrides.is_empty());
}

#[test]
fn the_list_is_searched_by_name_or_by_keys() {
    let mut screen = page(SettingsSection::Shortcuts);
    for query in ["close tab", "ctrl + w"] {
        fill_search(&mut screen, query);
        assert!(screen.exists(change("Close tab")), "{query}");
        assert!(!screen.exists(change("New tab")), "{query}");
    }
    fill_search(&mut screen, "zzzz");
    assert!(is_said(&screen, "No shortcut found"));
}

fn fill_search(screen: &mut Screen, query: &str) {
    let query = query.to_owned();
    screen.set(|browser| browser.send(SettingsCommand::SearchShortcuts(query)));
    screen.settle();
}

#[test]
fn typing_in_the_search_field_searches() {
    let mut screen = page(SettingsSection::Shortcuts);
    screen.click(role(Role::SearchInput).named("Search a name or keys"));
    screen.type_text("mini");
    let form = &screen.state().state().settings_form;
    assert_eq!(form.shortcut_query, "mini");
}

#[test]
fn a_choice_that_could_not_be_used_is_explained() {
    let mut browser = settings_page(SettingsSection::Shortcuts);
    let mut settings = (*browser.state().settings).clone();
    settings.shortcut_overrides = [
        (ids::CLOSE_TAB, "Nonsense+"),
        (ids::RELOAD, "Ctrl+T"),
        (ids::NEW_TAB, "Ctrl+T"),
    ]
    .map(|(action, keys)| (action.to_owned(), keys.to_owned()))
    .into();
    browser.send(SettingsCommand::Replace(Box::new(settings)));
    let screen = shown(browser);
    assert!(is_said(&screen, "Your choice could not be used."));
    assert!(is_said(&screen, "Ctrl+T now does"));
}

#[test]
fn keys_have_the_name_printed_on_the_keyboards_of_the_language() {
    let mut browser = settings_page(SettingsSection::Shortcuts);
    browser.arrange(|state| state.settings.language = LanguagePreference::French);
    let mut screen = shown(browser);
    let change = |action: &str| {
        let words = Words::new(Language::French);
        button(words.settings_change_keys(action).into_owned())
    };
    let row = screen.find(change("Rouvrir l’onglet fermé"));
    assert_eq!(row.value.as_deref(), Some("Ctrl+Maj+T"));
    for keys in ["ctrl+maj+t", "ctrl+shift+t"] {
        fill_search(&mut screen, keys);
        assert!(screen.exists(change("Rouvrir l’onglet fermé")), "{keys}");
        assert!(!screen.exists(change("Nouvel onglet")), "{keys}");
    }
}
