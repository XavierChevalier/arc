use super::*;
use solstice_application::features::settings::SettingsCommand;
use solstice_application::features::windows::WindowCommand;
use solstice_application::internal_page::{InternalPage, SettingsSection};
use solstice_application::state::Overlay;
use solstice_domain::shortcuts::ids;

#[test]
fn the_bar_opens_empty_to_open_a_tab() {
    let browser = ready();
    let bar = bar(&browser);
    assert_eq!((bar.mode, bar.text.as_str()), (CommandBarMode::NewTab, ""));
    assert_eq!(bar.target, None);
}

#[test]
fn editing_an_address_starts_from_the_whole_address_of_the_page() {
    let mut browser = Browser::new();
    let tab = browser.open("https://example.com/caf%C3%A9?q=1");
    open_bar(&mut browser, CommandBarMode::EditAddress);
    assert_eq!(bar(&browser).text, "https://example.com/café?q=1");
    assert_eq!(bar(&browser).target, Some(tab));
}

#[test]
fn enter_on_an_address_left_as_it_was_goes_to_that_address() {
    let mut browser = Browser::new();
    browser.open("https://example.com/a?q=1");
    open_bar(&mut browser, CommandBarMode::EditAddress);
    let target = &bar(&browser).suggestions[0].target;
    let url = "https://example.com/a?q=1".to_owned();
    assert_eq!(*target, SuggestionTarget::Navigate { url });
}

#[test]
fn a_shortcut_that_leads_elsewhere_does_not_leave_the_bar_above() {
    let mut browser = Browser::new();
    for id in [ids::HISTORY, ids::ARCHIVE, ids::SETTINGS, ids::PREVIOUS_TAB] {
        open_bar(&mut browser, CommandBarMode::NewTab);
        browser.send(Command::Action(id));
        assert_eq!(browser.window().overlay, None, "{id}");
    }
}

#[test]
fn a_shortcut_that_stays_there_leaves_the_bar_open() {
    let mut browser = Browser::new();
    browser.open("https://example.com/");
    for id in [ids::NEW_TAB, ids::ZOOM_IN, ids::TOGGLE_SIDEBAR] {
        open_bar(&mut browser, CommandBarMode::NewTab);
        browser.send(CommandBarCommand::SetText("tea".into()));
        browser.send(Command::Action(id));
        assert!(browser.window().command_bar().is_some(), "{id}");
    }
}

#[test]
fn a_page_of_the_browser_has_no_address_to_edit() {
    let mut browser = Browser::new();
    browser.open(&InternalPage::Settings(SettingsSection::Search).url());
    open_bar(&mut browser, CommandBarMode::EditAddress);
    assert_eq!(bar(&browser).text, "");
}

#[test]
fn without_a_page_every_address_opens_a_tab() {
    let mut browser = Browser::new();
    for mode in [CommandBarMode::EditAddress, CommandBarMode::AddSplit] {
        open_bar(&mut browser, mode);
        assert_eq!(bar(&browser).mode, CommandBarMode::NewTab);
    }
}

#[test]
fn a_split_is_made_next_to_the_tab_on_screen() {
    let mut browser = Browser::new();
    let tab = browser.open("https://example.com/");
    open_bar(&mut browser, CommandBarMode::AddSplit);
    assert_eq!(bar(&browser).target, Some(tab));
}

#[test]
fn the_tabs_used_last_come_first_when_nothing_is_typed() {
    let mut browser = Browser::new();
    open_named(&mut browser, "https://one.example/", "One");
    browser.advance(1_000);
    open_named(&mut browser, "https://two.example/", "Two");
    browser.advance(1_000);
    open_named(&mut browser, "https://three.example/", "Three");
    open_bar(&mut browser, CommandBarMode::NewTab);
    assert_eq!(titles(&browser)[..2], ["Two", "One"]);
}

#[test]
fn every_action_is_listed_when_the_bar_opens_on_actions() {
    let mut browser = Browser::new();
    open_bar(&mut browser, CommandBarMode::Actions);
    let rows = &bar(&browser).suggestions;
    let listed = |id| {
        let is_wanted = |row: &&_| matches!(row, solstice_domain::omnibox::Suggestion { target: SuggestionTarget::Action { id: found }, .. } if *found == id);
        rows.iter().find(is_wanted)
    };
    let settings = listed("settings").expect("the settings are an action");
    assert_eq!(settings.title, "settings");
    assert_eq!(settings.subtitle, "Ctrl+,");
    assert!(listed("new-board").is_some());
    assert!(
        listed("edit-address").is_none(),
        "only makes sense from a key"
    );
}

#[test]
fn an_action_shows_the_shortcut_the_user_chose() {
    let mut browser = Browser::new();
    let mut settings = (*browser.state().settings).clone();
    let override_of = ("settings".to_owned(), "Ctrl+Alt+Shift+,".to_owned());
    settings.shortcut_overrides.extend([override_of]);
    browser.send(SettingsCommand::Replace(Box::new(settings)));
    open_bar(&mut browser, CommandBarMode::Actions);
    type_text(&mut browser, "settings");
    let row = &bar(&browser).suggestions[0];
    assert_eq!(
        (row.title.as_str(), row.subtitle.as_str()),
        ("settings", "Ctrl+Alt+Shift+,")
    );
}

#[test]
fn opening_the_same_bar_again_keeps_what_was_typed() {
    let mut browser = ready();
    type_text(&mut browser, "sunrise");
    open_bar(&mut browser, CommandBarMode::NewTab);
    assert_eq!(bar(&browser).text, "sunrise");
    open_bar(&mut browser, CommandBarMode::Actions);
    assert_eq!(bar(&browser).text, "");
}

#[test]
fn closing_leaves_the_page_as_it_was() {
    let mut browser = Browser::new();
    let tab = browser.open("https://example.com/");
    open_bar(&mut browser, CommandBarMode::NewTab);
    type_text(&mut browser, "example.org");
    browser.send(CommandBarCommand::Close);
    assert!(!is_open(&browser));
    assert_eq!(browser.active_tab(), Some(tab));
}

#[test]
fn closing_the_bar_leaves_another_overlay_alone() {
    let mut browser = Browser::new();
    let window = browser.window_id();
    browser.arrange(|state| {
        state.windows.get_mut(&window).unwrap().overlay = Some(Overlay::SitePanel);
    });
    browser.send(CommandBarCommand::Close);
    assert_eq!(browser.window().overlay, Some(Overlay::SitePanel));
}

#[test]
fn a_mini_window_that_never_got_a_page_closes_with_its_bar() {
    let mut browser = Browser::new();
    let main = browser.window_id();
    browser.send(WindowCommand::NewMini);
    open_bar(&mut browser, CommandBarMode::NewTab);
    browser.send(CommandBarCommand::Close);
    assert_eq!(browser.state().windows.keys().collect::<Vec<_>>(), [&main]);
}
