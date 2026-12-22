//! Closing the last window while pages have something to lose.

use super::leaving::{OTHER, answer, asked, two_tabs};
use super::{PAGE, on_macos, quits};
use solstice_application::event::WindowEvent;
use solstice_application::features::prompts::{Answer, Departure};
use solstice_application::features::tabs::TabCommand;
use solstice_application::features::windows::WindowCommand;
use solstice_application::state::WindowKind;
use solstice_application::{Command, Event};
use solstice_domain::page::Disposition;
use solstice_testkit::browser::Browser;

#[test]
fn the_last_window_stays_until_its_pages_agree() {
    for (mut browser, departure) in [
        (Browser::new(), Departure::Browser),
        (on_macos(), Departure::Window),
    ] {
        let tab = browser.open(PAGE);
        let window = browser.window_id();
        browser.leave_unsaved(tab);
        let close = Event::Window(window, WindowEvent::CloseRequested);
        browser.handle(close.clone());
        assert_eq!(asked(&browser), Some((tab, departure)));
        answer(&mut browser, Answer::Refuse);
        assert_eq!(browser.engine().open_pages(), [tab]);
        assert!(!quits(&mut browser));

        browser.handle(close);
        answer(&mut browser, Answer::Accept);
        let quits = quits(&mut browser);
        assert_eq!(quits, departure == Departure::Browser);
        assert!(quits || browser.engine().open_pages().is_empty());
        assert!(browser.state().windows.is_empty());
    }
}

#[test]
fn on_macos_quitting_while_the_last_window_asks_ends_the_browser() {
    let mut browser = on_macos();
    let tab = browser.open(PAGE);
    browser.leave_unsaved(tab);
    browser.send(WindowCommand::Close);
    browser.send(WindowCommand::Quit);
    assert!(!quits(&mut browser));
    answer(&mut browser, Answer::Accept);
    assert!(quits(&mut browser));
}

#[test]
fn a_last_mini_window_waits_for_the_tabs_nobody_sees() {
    let close_page = |browser: &Browser| {
        let page = browser.active_tab().unwrap();
        Command::from(TabCommand::Close(page.into()))
    };
    let close_window = |_: &Browser| WindowCommand::Close.into();
    for close in [close_page, close_window] {
        for (mut browser, departure) in [
            (Browser::new(), Departure::Browser),
            (on_macos(), Departure::Window),
        ] {
            let main = browser.window_id();
            let hidden = browser.open(PAGE);
            browser.send(TabCommand::Open {
                url: OTHER.into(),
                disposition: Disposition::MiniWindow,
            });
            browser.send_from(main, WindowCommand::Close);
            assert_eq!(browser.window().kind, WindowKind::Mini);
            browser.leave_unsaved(hidden);
            browser.take_effects();

            browser.send(close(&browser));
            assert_eq!(asked(&browser), Some((hidden, departure)));
            answer(&mut browser, Answer::Accept);
            let quits = quits(&mut browser);
            assert_eq!(quits, departure == Departure::Browser);
            // The window that was opened to ask leaves with the other one.
            assert!(browser.state().windows.is_empty());
        }
    }
}

#[test]
fn a_mini_window_opened_during_the_question_still_closes() {
    let (mut browser, [_, tab]) = two_tabs(Browser::new());
    browser.leave_unsaved(tab);
    browser.send(WindowCommand::Quit);
    browser.send(WindowCommand::NewMini);
    assert_eq!(browser.state().windows.len(), 2);
    browser.send(Command::Dismiss);
    assert_eq!(browser.state().windows.len(), 1);
}

#[test]
fn a_tab_that_the_last_window_cannot_show_gets_one_for_its_question() {
    let mut browser = Browser::new();
    let tab = browser.open(PAGE);
    browser.leave_unsaved(tab);
    let main = browser.window_id();
    browser.send(WindowCommand::NewPrivate);
    browser.handle(Event::Window(main, WindowEvent::CloseRequested));
    assert_eq!(browser.active_tab(), None);
    browser.send(WindowCommand::Quit);
    assert!(!quits(&mut browser));
    assert_eq!(asked(&browser), Some((tab, Departure::Browser)));
    answer(&mut browser, Answer::Accept);
    assert!(quits(&mut browser));
}
