//! The settings page: the list of its sections, then each of them.

#![expect(
    clippy::panic,
    clippy::unwrap_used,
    reason = "a test that goes wrong should stop at once"
)]

mod choices;
mod links;
mod permissions;
mod pictures;
mod privacy;
mod search;
mod sections;
mod shortcuts;
mod spaces;
mod switches;

use crate::support::{Screen, screen};
use solstice_application::Event;
use solstice_application::event::{StorageEvent, WindowEvent};
use solstice_application::features::settings::SettingsCommand;
use solstice_application::internal_page::{InternalPage, SettingsSection};
use solstice_domain::geometry::Size;
use solstice_domain::settings::Settings;
use solstice_testkit::browser::Browser;
use solstice_ui::prelude::*;
use solstice_ui::testing::{Query, button, role};

fn settings_page(section: SettingsSection) -> Browser {
    let mut browser = Browser::new();
    browser.send(SettingsCommand::Open(section));
    answer_about_browsers(&mut browser);
    browser
}

/// The section that imports looks around by itself, and turns a ring until it knows.
fn answer_about_browsers(browser: &mut Browser) {
    if browser.state().import.is_looking {
        browser.storage(StorageEvent::BrowsersFound(Vec::new()));
    }
}

/// A window tall enough for most sections.
fn page(section: SettingsSection) -> Screen {
    shown(settings_page(section))
}

fn shown(browser: Browser) -> Screen {
    let mut screen = screen(browser);
    resize(&mut screen, Size::new(1_280.0, 1_600.0));
    screen
}

fn resize(screen: &mut Screen, size: Size) {
    screen.set(|browser| {
        let window = browser.window_id();
        let resized = WindowEvent::Resized { size, scale: 1.0 };
        browser.handle(Event::Window(window, resized));
    });
    screen.resize(size.width, size.height);
    screen.settle();
}

fn settings(screen: &Screen) -> &Settings {
    &screen.state().state().settings
}

/// Opens a list of choices and takes one.
fn choose(screen: &mut Screen, list: &str, choice: &str) {
    screen.click(role(Role::ComboBox).named(list));
    screen.settle();
    screen.click(role(Role::ListBoxOption).named(choice));
    screen.settle();
}

/// Opens the menu of a row and takes a line.
fn choose_in_menu(screen: &mut Screen, row: &str, line: &str) {
    screen.click(button(format!("More about {row}")));
    screen.settle();
    screen.click(role(Role::MenuItem).named(line));
    screen.settle();
}

fn field(name: &str) -> Query {
    role(Role::TextInput).named(name)
}

/// Types in a field, instead of what it holds.
fn fill(screen: &mut Screen, name: &str, text: &str) {
    screen.click(field(name));
    screen.press_key((Modifiers::CONTROL, Key::from('a')));
    screen.type_text(text);
}

/// Goes there with the Tab key.
fn focus(screen: &mut Screen, wanted: &Query) {
    const PATIENCE: usize = 200;
    for _ in 0..PATIENCE {
        screen.press_key(Key::Tab);
        if screen.is_focused(wanted) {
            return;
        }
    }
    panic!("the Tab key never reaches {wanted}");
}

fn is_said(screen: &Screen, words: &str) -> bool {
    screen.exists(role(Role::Label).containing(words))
}
