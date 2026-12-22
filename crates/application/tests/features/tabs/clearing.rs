//! Clearing the day, with several windows.

use super::{PAGE, archive, items, today};
use solstice_application::features::actions::is_available;
use solstice_application::features::tabs::TabCommand;
use solstice_application::features::windows::WindowCommand;
use solstice_domain::ids::{TabId, WindowId};
use solstice_domain::shortcuts::ids;
use solstice_testkit::browser::Browser;

/// Two windows on the same space, each with a tab on screen.
fn two_windows() -> (Browser, WindowId, [TabId; 2]) {
    let mut browser = Browser::new();
    let first = browser.window_id();
    let here = browser.open(PAGE);
    browser.send(WindowCommand::New);
    let there = browser.open("https://there.example/");
    (browser, first, [here, there])
}

#[test]
fn clearing_the_day_keeps_what_every_window_shows() {
    let (mut browser, first, [here, there]) = two_windows();
    let hidden = browser.open("https://hidden.example/");
    browser.activate(there);
    browser.send_from(first, TabCommand::ClearToday);
    assert_eq!(archive(&browser), [hidden]);
    assert_eq!(today(&browser), items([there, here]));
    assert_eq!(browser.engine().visible_pages(), [here, there]);
}

#[test]
fn a_day_that_is_all_on_screen_cannot_be_cleared() {
    let (mut browser, first, _) = two_windows();
    let can_clear = |browser: &Browser| {
        let window = browser.state().window(first).unwrap();
        is_available(browser.state(), window, ids::CLEAR_TODAY)
    };
    assert!(!can_clear(&browser));
    browser.open("https://more.example/");
    assert!(can_clear(&browser));
}
