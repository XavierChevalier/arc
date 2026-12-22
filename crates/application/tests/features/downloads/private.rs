//! Files of private windows: they are nobody's business once the window is closed.

use super::*;

fn receiving() -> (Browser, TabId) {
    let mut browser = Browser::new();
    browser.open("https://news.example/");
    browser.send(WindowCommand::NewPrivate);
    let tab = browser.open("https://files.example/");
    offer(&mut browser, FILE, tab, "gift.pdf", "application/pdf");
    answer_listing(&mut browser, &[]).unwrap();
    (browser, tab)
}

#[test]
fn a_file_is_listed_but_never_written_down() {
    let (mut browser, _) = receiving();
    assert_eq!(only(&browser).file_name, "gift.pdf");
    progress(&mut browser, FILE, 1_000, TransferState::Completed);
    assert_eq!(browser.documents().downloads, []);
}

#[test]
fn a_file_is_forgotten_with_the_window() {
    let (mut browser, _) = receiving();
    progress(&mut browser, FILE, 1_000, TransferState::Completed);
    browser.send(WindowCommand::Close);
    assert!(browser.state().downloads.is_empty());
}

#[test]
fn a_transfer_stops_with_the_window() {
    let (mut browser, _) = receiving();
    browser.take_effects();
    browser.send(WindowCommand::Close);
    let requests = engine_requests(&mut browser);
    assert!(requests.contains(&EngineRequest::CancelDownload(FILE)));
    assert!(browser.state().downloads.is_empty());
}

#[test]
fn a_file_without_a_place_yet_is_given_up_with_the_window() {
    let mut browser = Browser::new();
    browser.send(WindowCommand::NewPrivate);
    let tab = browser.open("https://files.example/");
    offer(&mut browser, FILE, tab, "gift.pdf", "application/pdf");
    browser.take_effects();
    browser.send(WindowCommand::Close);
    let requests = engine_requests(&mut browser);
    assert!(requests.contains(&EngineRequest::CancelDownload(FILE)));
}

#[test]
fn a_notification_does_not_name_the_file() {
    let (mut browser, _) = receiving();
    leave_the_browser(&mut browser);
    progress(&mut browser, FILE, 1_000, TransferState::Completed);
    let requests = browser.take_system_requests();
    let [SystemRequest::Notify { notification, .. }] = requests.as_slice() else {
        panic!("{requests:?}");
    };
    assert!(!format!("{notification:?}").contains("gift"));
}

#[test]
fn a_file_is_announced_in_the_private_window_only() {
    let (mut browser, _) = receiving();
    let regular = browser.state().focus_order[1];
    browser.handle(Event::Window(regular, WindowEvent::Focused(true)));
    progress(&mut browser, FILE, 1_000, TransferState::Completed);
    assert!(browser.state().window(regular).unwrap().toasts.is_empty());
}

#[test]
fn a_file_starts_again_with_the_cookies_it_came_with() {
    let (mut browser, tab) = receiving();
    progress(&mut browser, FILE, 300, TransferState::Interrupted);
    let regular = browser.state().focus_order[1];
    browser.handle(Event::Window(regular, WindowEvent::Focused(true)));
    browser.open("https://later.example/");
    browser.take_effects();
    browser.send(DownloadCommand::Retry(FILE));
    let url = ADDRESS.to_owned();
    let requests = engine_requests(&mut browser);
    assert_eq!(requests, [EngineRequest::Download { tab, url }]);
}
