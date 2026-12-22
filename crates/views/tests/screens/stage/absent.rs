//! What a pane says when its page is not there.

use super::situations::{STORY, in_french, on_page, on_stage, reading, two_panes, window_of};
use crate::support::{Screen, screen};
use solstice_application::Command;
use solstice_application::features::browsing::PageCommand;
use solstice_application::features::command_bar::CommandBarCommand;
use solstice_application::features::windows::WindowCommand;
use solstice_domain::ids::TabId;
use solstice_domain::omnibox::CommandBarMode;
use solstice_domain::page::PageError;
use solstice_testkit::browser::Browser;
use solstice_ui::prelude::Role;
use solstice_ui::testing::{button, role};

fn failed(name: &str, url: &str) -> (Screen, TabId) {
    let (mut browser, tab) = reading();
    on_page(&mut browser, tab, |page| {
        page.error = Some(PageError {
            code: -1,
            name: name.into(),
            url: url.into(),
        });
    });
    (screen(browser), tab)
}

fn title(screen: &Screen) -> String {
    screen.find(on_stage(role(Role::Heading))).name
}

#[test]
fn an_empty_space_invites_to_open_the_command_bar() {
    let mut screen = screen(Browser::new());
    assert_eq!(title(&screen), "Clear sky");
    screen.click(button("Search or enter an address"));
    let open = CommandBarCommand::Open(CommandBarMode::NewTab);
    assert_eq!(screen.messages(), [Command::from(open)]);
}

#[test]
fn usual_errors_are_told_in_plain_words() {
    let expected = [
        ("ERR_INTERNET_DISCONNECTED", "You are offline"),
        ("ERR_NAME_NOT_RESOLVED", "example.com cannot be found"),
        ("ERR_CONNECTION_REFUSED", "example.com does not answer"),
        (
            "ERR_CONNECTION_TIMED_OUT",
            "example.com takes too long to answer",
        ),
        (
            "ERR_CONNECTION_RESET",
            "The connection to example.com was cut",
        ),
        (
            "ERR_TOO_MANY_REDIRECTS",
            "example.com goes round in circles",
        ),
        (
            "ERR_SSL_PROTOCOL_ERROR",
            "No safe connection to example.com",
        ),
        ("ERR_BLOCKED_BY_CLIENT", "This page was blocked"),
        ("ERR_INVALID_URL", "This address does not lead to a page"),
        ("ERR_SOMETHING_NEW", "example.com cannot be shown"),
    ];
    for (name, words) in expected {
        let (screen, _) = failed(name, STORY);
        assert_eq!(title(&screen), words, "{name}");
        assert!(screen.exists(name), "the code is there for who can use it");
    }
}

#[test]
fn a_missing_file_has_no_host_to_blame() {
    let (missing, _) = failed("ERR_FILE_NOT_FOUND", "file:///home/ada/letter.html");
    assert_eq!(title(&missing), "This file does not exist");
    let (other, _) = failed("ERR_FAILED", "file:///home/ada/letter.html");
    assert_eq!(title(&other), "This page cannot be shown");
}

#[test]
fn a_page_that_failed_can_be_tried_again() {
    let (mut screen, tab) = failed("ERR_CONNECTION_REFUSED", STORY);
    assert!(screen.frame().surfaces.is_empty(), "nothing shows behind");
    screen.click(button("Try again"));
    let reload = PageCommand::Reload {
        ignore_cache: false,
    };
    assert_eq!(screen.messages(), [Command::Page(tab, reload)]);
}

#[test]
fn a_page_that_crashed_can_be_tried_again() {
    let (mut browser, tab) = reading();
    browser.arrange(in_french);
    on_page(&mut browser, tab, |page| page.crashed = true);
    let mut screen = screen(browser);
    assert_eq!(title(&screen), "Cette page s’est arrêtée");
    screen.click(button("Réessayer"));
    let reload = PageCommand::Reload {
        ignore_cache: false,
    };
    assert_eq!(screen.messages(), [Command::Page(tab, reload)]);
}

#[test]
fn a_tab_saved_with_no_page_in_it_can_be_corrected() {
    let (mut browser, tab) = reading();
    browser.arrange(|state| {
        let saved = state.workspace.set_url(tab, "javascript:alert(1)");
        saved.unwrap();
        state.pages.remove(&tab);
    });
    let mut screen = screen(browser);
    assert_eq!(title(&screen), "This address does not lead to a page");
    assert!(screen.exists("javascript:alert(1)"));
    screen.click(on_stage(button("Edit address")));
    let edit = CommandBarCommand::Open(CommandBarMode::EditAddress);
    assert_eq!(screen.messages(), [Command::from(edit)]);
}

#[test]
fn a_page_shown_in_another_window_can_be_brought_here() {
    let (mut browser, tab) = reading();
    let first = browser.window_id();
    let space = browser.window().space;
    browser.send(WindowCommand::New);
    let second = browser.window_id();
    assert_ne!(first, second);
    browser.arrange(|state| {
        for window in state.windows.values_mut() {
            window.active.insert(space, tab);
        }
    });
    let mut behind = window_of(browser, first);
    assert_eq!(title(&behind), "This page is in another window");
    assert!(behind.frame().surfaces.is_empty());
    behind.click(button("Go to the other window"));
    behind.click(button("Bring it here"));
    let expected = [second, first].map(|window| Command::from(WindowCommand::Focus(window)));
    assert_eq!(behind.messages(), expected);
    assert_eq!(behind.frame().surfaces[0].surface, tab.0, "it came");
}

#[test]
fn a_pane_that_fails_leaves_the_other_one_alone() {
    let (mut browser, tabs) = two_panes();
    on_page(&mut browser, tabs[1], |page| page.crashed = true);
    let screen = screen(browser);
    let surfaces: Vec<_> = screen
        .frame()
        .surfaces
        .iter()
        .map(|page| page.surface)
        .collect();
    assert_eq!(surfaces, [tabs[0].0]);
}
