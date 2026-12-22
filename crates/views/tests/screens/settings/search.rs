//! Search engines.

use super::*;

fn engine(screen: &Screen, name: &str) -> bool {
    let mut engines = settings(screen).search_engines.iter();
    engines.any(|engine| engine.name == name)
}

fn default_engine(screen: &Screen) -> &str {
    settings(screen).default_engine().map_or("", |it| &it.name)
}

#[test]
fn the_engine_of_the_command_bar_is_chosen_in_a_list_or_from_its_row() {
    let mut screen = page(SettingsSection::Search);
    choose(&mut screen, "Search with", "Wikipedia");
    assert_eq!(default_engine(&screen), "Wikipedia");
    choose_in_menu(&mut screen, "GitHub", "Use by default");
    assert_eq!(default_engine(&screen), "GitHub");
}

#[test]
fn an_engine_is_added_without_the_mouse() {
    let mut screen = page(SettingsSection::Search);
    screen.click(button("New engine"));
    screen.settle();
    assert!(screen.is_focused(field("Name")));
    for text in ["Harbour", "har", "https://harbour.example/?q=%s"] {
        screen.type_text(text);
        screen.press_key(Key::Tab);
    }
    screen.press_key(Key::Enter);
    screen.settle();
    assert!(engine(&screen, "Harbour"));
    assert!(!screen.exists(role(Role::Form)));
}

#[test]
fn a_mistake_is_explained_under_its_field() {
    let mut screen = page(SettingsSection::Search);
    screen.click(button("New engine"));
    screen.settle();
    screen.click(button("Add"));
    screen.settle();
    let name = screen.bounds(field("Name"));
    let why = screen.bounds(role(Role::Label).named("Give it a name."));
    assert!(why.y >= name.bottom() && why.x < name.right());
    screen.type_text("Harbour");
    fill(&mut screen, "Keyword", "w");
    screen.click(button("Add"));
    screen.settle();
    assert!(!is_said(&screen, "Give it a name."));
    assert!(is_said(&screen, "Wikipedia already uses this keyword."));
}

#[test]
fn an_engine_is_changed_in_the_place_of_its_row() {
    let mut screen = page(SettingsSection::Search);
    screen.click(button("Edit Bing"));
    screen.settle();
    assert!(!screen.exists(button("Edit Bing")));
    fill(&mut screen, "Name", "Boats");
    screen.click(button("Save"));
    screen.settle();
    assert!(engine(&screen, "Boats"));
    assert!(!engine(&screen, "Bing"));
}

#[test]
fn escape_leaves_the_form() {
    let mut screen = page(SettingsSection::Search);
    screen.click(button("New engine"));
    screen.settle();
    screen.type_text("Harbour");
    screen.press_key(Key::Escape);
    screen.settle();
    assert!(!screen.exists(role(Role::Form)));
    assert!(!engine(&screen, "Harbour"));
}

#[test]
fn an_engine_is_removed_from_its_menu_unless_it_is_the_last() {
    let mut screen = page(SettingsSection::Search);
    choose_in_menu(&mut screen, "Bing", "Remove");
    assert!(!engine(&screen, "Bing"));
    screen.set(|browser| browser.arrange(|state| state.settings.search_engines.truncate(1)));
    screen.settle();
    screen.click(button("More about DuckDuckGo"));
    screen.settle();
    let remove = role(Role::MenuItem).named("Remove");
    assert!(screen.find(remove).disabled);
}

#[test]
fn the_page_says_who_receives_what_is_typed() {
    let mut screen = page(SettingsSection::Search);
    let said = |screen: &Screen| {
        let suggestions = role(Role::Switch).named("Suggest searches as you type");
        screen.find(suggestions).description.unwrap_or_default()
    };
    assert!(said(&screen).contains("is sent to DuckDuckGo"));
    choose(&mut screen, "Search with", "GitHub");
    assert!(said(&screen).contains("GitHub makes no suggestions"));
}
