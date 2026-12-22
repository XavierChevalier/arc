//! What the bar shows.

use super::{Browser, CommandBarMode, bar, field, option, typed};
use crate::support::screen;
use solstice_application::features::command_bar::CommandBarCommand;
use solstice_application::features::settings::SettingsCommand;
use solstice_domain::settings::LanguagePreference;
use solstice_ui::prelude::Role;
use solstice_ui::scene::{Command as Paint, Rect};
use solstice_ui::testing::{button, key, label, role};

/// Whether the middle of the second is in the first.
fn holds(outer: Rect, inner: Rect) -> bool {
    let [x, y] = inner.center();
    outer.contains(x, y)
}

#[test]
fn the_field_has_the_focus_as_soon_as_the_bar_opens() {
    let screen = screen(bar(CommandBarMode::NewTab));
    assert!(screen.is_focused(field()));
}

#[test]
fn the_panel_is_centred_over_the_card() {
    let browser = bar(CommandBarMode::NewTab);
    let card = browser.state().layout(browser.window()).card;
    let screen = screen(browser);
    let panel = screen.bounds(role(Role::Dialog));
    let middle = panel.x + panel.width / 2.0;
    assert!((middle - (card.x + card.width / 2.0)).abs() < 0.6);
    assert!(panel.y > card.y && panel.y < card.y + card.height / 3.0);
}

#[test]
fn each_mode_says_what_it_is_for() {
    for (mode, title) in [
        (CommandBarMode::NewTab, "Command bar"),
        (CommandBarMode::EditAddress, "Address of this page"),
        (CommandBarMode::AddSplit, "Add a page next to this one"),
        (CommandBarMode::Actions, "Actions"),
    ] {
        let screen = screen(bar(mode));
        assert!(screen.exists(role(Role::Dialog).named(title)), "{title}");
    }
}

#[test]
fn it_speaks_the_language_of_the_settings() {
    let mut browser = bar(CommandBarMode::NewTab);
    let mut settings = (*browser.state().settings).clone();
    settings.language = LanguagePreference::French;
    browser.send(SettingsCommand::Replace(Box::new(settings)));
    let screen = screen(browser);
    assert!(screen.exists(role(Role::Dialog).named("Barre de commande")));
}

#[test]
fn a_row_says_its_title_its_address_and_what_it_is() {
    let screen = screen(typed(bar(CommandBarMode::NewTab), "sol"));
    let row = screen.find(option("Solstice at the lake"));
    let description = row.description.unwrap_or_default();
    assert_eq!(description, "photos.example/solstice, History");
    let screen_of_tab = screen.find(option("Solstice"));
    let description = screen_of_tab.description.unwrap_or_default();
    assert!(description.ends_with("Open tab"), "{description}");
}

#[test]
fn an_action_says_its_shortcut() {
    let screen = screen(typed(bar(CommandBarMode::Actions), "new tab"));
    let row = screen.find(option("new tab"));
    assert_eq!(row.description.as_deref(), Some("Ctrl+T"));
}

#[test]
fn the_picked_engine_is_shown_in_the_field_and_can_be_put_away() {
    let mut browser = typed(bar(CommandBarMode::NewTab), "w");
    browser.send(CommandBarCommand::PickEngine);
    let mut screen = screen(browser);
    screen.click(button("Stop searching with Wikipedia"));
    assert_eq!(screen.messages(), [CommandBarCommand::DropEngine.into()]);
    assert!(!screen.exists(button("Stop searching with Wikipedia")));
}

#[test]
fn an_unknown_action_is_said_to_be_unknown() {
    let screen = screen(typed(bar(CommandBarMode::Actions), "zzzz"));
    assert!(screen.exists(label("No action goes by that name")));
    assert!(!screen.exists(role(Role::ListBoxOption)));
}

#[test]
fn every_action_is_within_reach_and_the_panel_stays_in_the_window() {
    let mut screen = screen(bar(CommandBarMode::Actions));
    let count = screen.find_all(role(Role::ListBoxOption)).len();
    assert!(count > 12);
    // The highlight wraps around: one step back is the last row.
    screen.set(|browser: &mut Browser| browser.send(CommandBarCommand::SelectPrevious));
    screen.settle();
    let rows = screen.find_all(role(Role::ListBoxOption));
    let last = rows.last().expect("a row");
    let panel = screen.bounds(role(Role::Dialog));
    assert!(last.selected);
    assert!(holds(panel, last.bounds));
    assert!(panel.y + panel.height <= 800.0);
}

#[test]
fn the_panel_grows_with_its_rows_little_by_little() {
    let mut screen = screen(typed(bar(CommandBarMode::NewTab), "zzz"));
    screen.settle();
    let small = screen.bounds(key("panel")).height;
    screen.set(|browser: &mut Browser| {
        *browser = typed(std::mem::replace(browser, Browser::new()), "sol");
    });
    screen.advance(50.0);
    let growing = screen.bounds(key("panel")).height;
    screen.settle();
    let large = screen.bounds(key("panel")).height;
    assert!(
        small < growing && growing < large,
        "{small} {growing} {large}"
    );
}

#[test]
fn a_closed_bar_fades_away() {
    let mut screen = screen(bar(CommandBarMode::NewTab));
    screen.settle();
    screen.set(|browser: &mut Browser| browser.send(CommandBarCommand::Close));
    assert!(!screen.exists(role(Role::Dialog)));
    assert!(!screen.is_idle());
    screen.settle();
    assert!(!screen.exists(key("panel")));
}

#[test]
fn the_row_that_repeats_what_is_typed_does_not_blink() {
    let mut screen = screen(bar(CommandBarMode::NewTab));
    screen.set(|browser| browser.send(CommandBarCommand::SetText("zzyx".into())));
    screen.settle();
    screen.set(|browser| browser.send(CommandBarCommand::SetText("zzyxq".into())));
    let rows = screen.find_all(role(Role::ListBoxOption));
    assert_eq!(rows[0].name, "zzyxq");
    let shades = screen
        .scene()
        .commands
        .iter()
        .filter_map(|paint| match paint {
            Paint::Push(layer) => Some(layer.opacity),
            _ => None,
        });
    assert!(
        shades.fold(1.0, f32::min) > 0.99,
        "a row starts from nothing again"
    );
}
