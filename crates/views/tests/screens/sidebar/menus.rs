//! What a press with the secondary button offers.

#![allow(clippy::unwrap_used, reason = "a helper that fails fails its test")]

use super::furnished::{Home, known, row, wake, with_sidebar};
use crate::support::{Screen, screen, screen_with};
use solstice_application::features::command_bar::CommandBarCommand;
use solstice_application::features::folders::{FeedStatus, FolderCommand};
use solstice_application::features::spaces::SpaceCommand;
use solstice_application::features::splits::SplitCommand;
use solstice_application::features::tabs::TabCommand;
use solstice_application::features::windows::WindowCommand;
use solstice_domain::ids::ItemId;
use solstice_domain::shortcuts::{Keymap, ids};
use solstice_domain::workspace::{FeedSource, FolderContent, SplitSide};
use solstice_testkit::browser::Browser;
use solstice_ui::Fonts;
use solstice_ui::input::Key;
use solstice_ui::prelude::Role;
use solstice_ui::testing::{Found, Query, key, role};

fn entry(name: &str) -> Query {
    role(Role::MenuItem).named(name)
}

fn entries(screen: &Screen) -> Vec<Found> {
    let [plain, ticked] = [Role::MenuItem, Role::MenuItemCheckBox].map(role);
    let mut found = screen.find_all(plain);
    found.extend(screen.find_all(ticked));
    found
}

fn names(screen: &Screen) -> Vec<String> {
    let found = entries(screen).into_iter();
    found.map(|entry| entry.name).collect()
}

/// A browser with something of everything a menu can be about.
fn well_stocked() -> Browser {
    let mut home = Home::new();
    home.add_space("Atelier", "flask", "after-rain");
    let radio = home.favorite("https://radio.example.net/", "Radio");
    let handbook = home.pinned("https://docs.example.org/", "Handbook");
    let flats = home.folder("Flats");
    home.filed(flats, "https://flats.example.com/12", "Canal");
    let recipes = home.folder("Recipes");
    let feed = FeedSource {
        url: "https://food.example.com/feed".to_owned(),
        refresh_minutes: 60,
    };
    home.workspace.set_feed(recipes, Some(feed)).unwrap();
    let news = home.today("https://news.example.com/", "News");
    let second = home.today("https://news.example.com/2", "Second");
    let map = home.today("https://map.example.com/", "Map");
    let trains = home.today("https://trains.example.com/", "Trains");
    home.split(map, trains);
    let talk = home.today("https://talks.example.com/", "Talk");
    home.today("https://weather.example.com/", "Weather");
    let mut browser = home.browser();
    browser.send(TabCommand::Activate(second.into()));
    browser.send(TabCommand::Close(second.into()));
    browser.send(TabCommand::Activate(talk.into()));
    wake(
        &mut browser,
        &[radio, handbook, news, map, trains, talk],
        |_| {},
    );
    // Its feed was just read: it can be read again.
    let status = FeedStatus {
        refreshed_at: Some(browser.now()),
        ..FeedStatus::default()
    };
    browser.arrange(|state| {
        state.feeds.insert(recipes, status);
    });
    browser.take_effects();
    browser
}

/// Everything the browser is, and everything it asked for.
fn situation(browser: &mut Browser) -> String {
    format!("{:?} {:?}", browser.take_effects(), browser.state())
}

/// Chooses each entry in turn, in a browser of its own, and checks that something comes of it.
fn assert_every_entry_works(browser: fn() -> Browser, on: &Query) {
    // Reading the fonts again for each entry would take most of the time.
    let fonts = Fonts::embedded();
    let open = || {
        let mut screen = screen_with(fonts.clone(), browser());
        screen.secondary_click(on);
        screen
    };
    let offered = entries(&open());
    assert!(!offered.is_empty());
    for (index, entry) in offered.iter().enumerate() {
        if entry.disabled || entry.expanded.is_some() || entry.checked == Some(true) {
            continue;
        }
        let mut screen = open();
        let mut before = String::new();
        screen.set(|browser| before = situation(browser));
        let place = entries(&screen)[index].bounds.center();
        screen.click_at(place[0], place[1]);
        let mut after = String::new();
        screen.set(|browser| after = situation(browser));
        assert_ne!(before, after, "{} does nothing on {on:?}", entry.name);
    }
}

#[test]
fn no_entry_is_there_for_nothing() {
    let rows = [
        "Handbook",
        "Flats",
        "Recipes",
        "News",
        "Map and 1 more side by side",
    ];
    for title in rows {
        assert_every_entry_works(well_stocked, &row(title));
    }
    let favorite = role(Role::ListItem).named("Radio");
    assert_every_entry_works(well_stocked, &favorite);
    for space in ["Home", "Atelier"] {
        assert_every_entry_works(well_stocked, &role(Role::Tab).named(space));
    }
    assert_every_entry_works(well_stocked, &role(Role::Heading).named("Home"));
    assert_every_entry_works(well_stocked, &key("navigation"));
}

#[test]
fn a_private_window_only_offers_what_it_can_do() {
    fn private() -> Browser {
        let mut browser = well_stocked();
        browser.send(WindowCommand::NewPrivate);
        browser.send(CommandBarCommand::Close);
        browser.open_titled("https://one.example.com/", "One");
        browser.open_titled("https://two.example.com/", "Two");
        browser
    }
    assert_every_entry_works(private, &row("One"));
    assert_every_entry_works(private, &key("navigation"));
    let mut screen = screen(private());
    screen.secondary_click(role(Role::Tab));
    let names = names(&screen);
    assert!(!names.is_empty());
    for edits in ["Edit space…", "Delete space…", "New space", "Rename"] {
        assert!(!names.iter().any(|name| name == edits), "{names:?}");
    }
}

fn choose(browser: Browser, on: impl Into<Query>, entries: &[&str]) -> Screen {
    let mut screen = screen(browser);
    screen.secondary_click(on);
    for name in entries {
        screen.click(entry(name));
        screen.settle();
    }
    screen
}

#[test]
fn a_tab_can_go_to_another_space() {
    let known = known();
    let mut browser = known.browser;
    browser.send(SpaceCommand::StartCreating);
    browser.send(SpaceCommand::SaveDraft);
    let garden = browser.window().space;
    browser.send(SpaceCommand::Switch(known.space));
    let name = browser
        .state()
        .workspace
        .space(garden)
        .unwrap()
        .name
        .clone();
    let screen = choose(browser, row("News"), &["Move to space", &name]);
    let moves = TabCommand::MoveToSpace {
        items: vec![known.news.into()],
        space: garden,
    };
    assert_eq!(screen.messages(), [moves.into()]);
}

#[test]
fn a_tab_can_be_shown_beside_the_one_on_screen() {
    let known = known();
    let screen = choose(
        known.browser,
        row("News"),
        &["Show beside the current tab", "Below"],
    );
    let beside = SplitCommand::With {
        target: known.talk.into(),
        tab: known.news,
        side: SplitSide::Bottom,
    };
    assert_eq!(screen.messages(), [beside.into()]);
}

#[test]
fn the_tab_on_screen_is_not_offered_beside_itself() {
    let screen = choose(known().browser, row("Talk"), &[]);
    let names = names(&screen);
    assert!(!names.contains(&"Show beside the current tab".to_owned()));
}

#[test]
fn a_favourite_is_renamed_under_the_pebbles() {
    let favorite = role(Role::ListItem).named("Radio");
    let mut screen = screen(well_stocked());
    let pebble = screen.bounds(&favorite);
    screen.secondary_click(&favorite);
    screen.click(entry("Rename"));
    let field = role(Role::TextInput).named("New name");
    assert!(screen.is_focused(&field));
    let place = screen.bounds(&field);
    assert!(place.y >= pebble.bottom());
    screen.type_text("Waves");
    screen.press_key(Key::Enter);
    assert!(!screen.exists(&field));
    assert!(screen.exists(role(Role::ListItem).named("Waves")));
}

#[test]
fn several_rows_are_treated_together() {
    let known = known();
    let rows: Vec<ItemId> = vec![known.news.into(), known.map.into()];
    let browser = with_sidebar(known.browser, |sidebar| {
        sidebar.selection = rows.iter().copied().collect();
    });
    let screen = choose(browser, row("News"), &["Put in a new folder"]);
    assert_eq!(screen.messages(), [FolderCommand::Wrap(rows).into()]);
}

#[test]
fn entries_show_the_shortcuts_of_the_user() {
    let mut browser = known().browser;
    let platform = browser.state().environment.platform;
    let mine = [(ids::RENAME_TAB.to_owned(), "Ctrl+Alt+J".to_owned())];
    browser.arrange(|state| state.keymap = Keymap::new(platform, &mine.into()));
    let screen = choose(browser, row("News"), &[]);
    let rename = screen.find(entry("Rename"));
    assert_eq!(rename.description.as_deref(), Some("Ctrl+Alt+J"));
}

#[test]
fn a_folder_can_take_one_of_our_drawings_as_its_icon() {
    let known = known();
    let mut screen = screen(known.browser);
    screen.secondary_click(row("Flats"));
    screen.click(role(Role::MenuItemRadio).named("House"));
    let folder = screen.state().state().workspace.folder(known.flats);
    assert_eq!(folder.unwrap().icon.as_deref(), Some("home"));
}

#[test]
fn a_folder_can_go_with_its_tabs_or_without_them() {
    for (label, content) in [
        ("Remove the folder, keep its tabs", FolderContent::Keep),
        ("Delete the folder and its tabs", FolderContent::Archive),
    ] {
        let known = known();
        let screen = choose(known.browser, row("Flats"), &[label]);
        let folder = known.flats;
        let delete = FolderCommand::Delete { folder, content };
        assert_eq!(screen.messages(), [delete.into()]);
    }
}
