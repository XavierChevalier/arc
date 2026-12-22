//! The list of the sections.

use super::*;

const NAMES: [(SettingsSection, &str); 11] = [
    (SettingsSection::General, "General"),
    (SettingsSection::Appearance, "Appearance"),
    (SettingsSection::Spaces, "Spaces and profiles"),
    (SettingsSection::Search, "Search"),
    (SettingsSection::Links, "Links"),
    (SettingsSection::Shortcuts, "Shortcuts"),
    (SettingsSection::Privacy, "Privacy"),
    (SettingsSection::Passwords, "Passwords"),
    (SettingsSection::Downloads, "Downloads"),
    (SettingsSection::Import, "Import and export"),
    (SettingsSection::About, "About"),
];

fn list() -> Query {
    role(Role::TabList).named("Sections of the settings")
}

fn tab(name: &str) -> Query {
    role(Role::Tab).named(name).within(list())
}

fn section(screen: &Screen) -> Option<SettingsSection> {
    let tab = screen.state().active_tab()?;
    match screen.state().state().internal_page(tab)? {
        InternalPage::Settings(section) => Some(section),
        _ => None,
    }
}

#[test]
fn every_section_opens_from_the_list() {
    let mut screen = page(SettingsSection::About);
    for (wanted, name) in NAMES {
        screen.click(tab(name));
        screen.set(answer_about_browsers);
        screen.settle();
        assert_eq!(section(&screen), Some(wanted));
        let selected = screen.find_all(role(Role::Tab).within(list()));
        let selected = selected.iter().filter(|tab| tab.selected);
        assert_eq!(selected.map(|tab| &*tab.name).collect::<Vec<_>>(), [name]);
    }
}

#[test]
fn arrows_go_from_a_section_to_the_next() {
    let mut screen = page(SettingsSection::General);
    focus(&mut screen, &tab("General"));
    screen.press_key(Key::ArrowDown);
    screen.press_key(Key::Enter);
    screen.settle();
    assert_eq!(section(&screen), Some(SettingsSection::Appearance));
}

#[test]
fn a_narrow_pane_keeps_the_icons_and_tells_their_names() {
    let mut screen = page(SettingsSection::Privacy);
    let wide = screen.bounds(list()).width;
    resize(&mut screen, Size::new(760.0, 700.0));
    assert!(screen.bounds(list()).width < wide / 3.0);
    screen.hover(tab("Search"));
    screen.advance(1_000.0);
    assert_eq!(screen.tooltip(), Some("Search"));
}

/// Nothing may stick out of the card, however little room is left.
#[test]
fn every_control_fits_in_a_narrow_pane() {
    for (section, name) in NAMES {
        let mut screen = page(section);
        resize(&mut screen, Size::new(620.0, 1_600.0));
        let roles = [Role::Button, Role::Switch, Role::ComboBox, Role::TextInput];
        for control in roles.into_iter().flat_map(|it| screen.find_all(role(it))) {
            let edge = control.bounds.right();
            assert!(edge <= 620.0, "{name}: {} ends at {edge}", control.name);
        }
    }
}
