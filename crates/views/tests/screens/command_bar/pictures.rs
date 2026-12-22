//! The bar, compared with reference pictures.

use super::{Browser, CommandBarMode, answer, bar, open, typed};
use crate::support::{crop, draw, screen};
use solstice_application::features::command_bar::CommandBarCommand;
use solstice_application::features::settings::SettingsCommand;
use solstice_domain::geometry::Rect;
use solstice_domain::settings::LanguagePreference;
use solstice_domain::theme::Appearance;
use solstice_testkit::golden::assert_golden;
use solstice_ui::Fonts;

/// The panel and its light, without the rest of the window, once `text` is typed.
fn assert_looks(name: &str, browser: Browser, text: Option<&str>) {
    let panel = Rect::new(400.0, 40.0, 736.0, 640.0);
    let pages = browser.engine().open_pages();
    let mut screen = screen(browser);
    if let Some(text) = text {
        screen.type_text(text);
        screen.set(answer);
    }
    screen.settle();
    let picture = draw(&screen, &Fonts::embedded(), &pages, 1.0);
    assert_golden(
        &format!("screens/command-bar-{name}"),
        &crop(&picture, panel, 1.0),
    );
}

fn at_night_in_french(mut browser: Browser) -> Browser {
    let mut settings = (*browser.state().settings).clone();
    settings.appearance = Appearance::Dark;
    settings.language = LanguagePreference::French;
    browser.send(SettingsCommand::Replace(Box::new(settings)));
    browser
}

#[test]
fn suggestions() {
    assert_looks("suggestions", bar(CommandBarMode::NewTab), Some("sol"));
}

#[test]
fn suggestions_at_night() {
    let browser = at_night_in_french(bar(CommandBarMode::NewTab));
    assert_looks("suggestions-night", browser, Some("sol"));
}

#[test]
fn a_picked_engine() {
    let mut browser = at_night_in_french(typed(bar(CommandBarMode::NewTab), "w"));
    browser.send(CommandBarCommand::PickEngine);
    assert_looks("engine", browser, Some("aurore"));
}

#[test]
fn an_offered_engine() {
    assert_looks("offer", bar(CommandBarMode::NewTab), Some("w"));
}

#[test]
fn actions() {
    assert_looks("actions", bar(CommandBarMode::Actions), None);
}

#[test]
fn the_address_of_a_page_with_long_names() {
    let mut browser = super::browser();
    let title = "The complete and unabridged reference manual of everything known about sundials";
    let url = "https://docs.example.com/a/very/long/path/that/goes/on/and/on?with=parameters";
    open(&mut browser, url, title);
    open(&mut browser, "https://example.com/", "Example");
    browser.send(CommandBarCommand::Open(CommandBarMode::AddSplit));
    assert_looks("long", browser, None);
}
