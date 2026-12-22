//! The first launch.

use super::*;

fn shows_welcome(browser: &Browser, window: &Window) -> bool {
    let tab = browser.state().active_tab(window);
    tab.and_then(|tab| browser.state().internal_page(tab)) == Some(InternalPage::Welcome)
}

#[test]
fn the_first_launch_opens_the_welcome_page() {
    let browser = Browser::first_launch();
    assert!(shows_welcome(&browser, browser.window()));
    assert_eq!(browser.state().welcome, WelcomeStep::Hello);
}

#[test]
fn it_comes_only_once_even_unfinished() {
    let mut browser = Browser::first_launch();
    let tab = browser.active_tab().unwrap();
    browser.arrange(|state| {
        state.workspace.remove(tab).unwrap();
    });
    let browser = browser.relaunch();
    assert_eq!(browser.state().workspace.tab_count(), 0);
}

#[test]
fn an_address_given_at_the_first_launch_comes_before_the_welcome_page() {
    let mut boot = boot_with(Documents::default());
    boot.addresses = vec!["https://example.com/".into()];
    let browser = Browser::first_launch_with(boot);
    let state = browser.state();
    let tab = browser.active_tab().unwrap();
    assert_eq!(state.address(tab), Some("https://example.com/"));
    // It has a window of its own; the welcome page waits behind.
    let welcome = state.workspace.tabs().next().unwrap();
    assert_eq!(
        InternalPage::parse(&welcome.url),
        Some(InternalPage::Welcome)
    );
}

#[test]
fn steps_go_forth_and_back_and_stop_at_both_ends() {
    let mut browser = Browser::first_launch();
    let mut seen = Vec::new();
    browser.send(WelcomeCommand::Back);
    for command in [WelcomeCommand::Next; 5]
        .into_iter()
        .chain([WelcomeCommand::Back])
    {
        seen.push(browser.state().welcome);
        browser.send(command);
    }
    assert_eq!(
        seen,
        [
            WelcomeStep::Hello,
            WelcomeStep::Colors,
            WelcomeStep::Import,
            WelcomeStep::Privacy,
            WelcomeStep::Ready,
            WelcomeStep::Ready,
        ]
    );
    assert_eq!(browser.state().welcome, WelcomeStep::Privacy);
}

#[test]
fn browsers_are_looked_for_when_their_turn_comes_and_only_once() {
    let mut browser = Browser::first_launch();
    browser.take_effects();
    browser.send(WelcomeCommand::Next);
    assert_eq!(files(&mut browser), []);
    browser.send(WelcomeCommand::Next);
    assert_eq!(files(&mut browser), [FileRequest::LookForBrowsers]);
    browser.storage(StorageEvent::BrowsersFound(Vec::new()));
    browser.send(WelcomeCommand::Back);
    browser.send(WelcomeCommand::Next);
    assert_eq!(files(&mut browser), []);
}

#[test]
fn finishing_leaves_a_clean_window_for_good() {
    let mut browser = Browser::first_launch();
    browser.send(WelcomeCommand::Next);
    browser.send(WelcomeCommand::Finish);
    assert_eq!(browser.active_tab(), None);
    assert_eq!(browser.state().workspace.tab_count(), 0);
    assert_eq!(browser.state().workspace.archive(), []);
    assert!(browser.documents().session.welcomed);
    let browser = browser.relaunch();
    assert_eq!(browser.active_tab(), None);
}

#[test]
fn finishing_from_another_space_closes_the_page_there() {
    let mut browser = Browser::first_launch();
    let window = browser.window_id();
    browser.send(SpaceCommand::StartCreating);
    browser.send(SpaceCommand::SaveDraft);
    browser.send_from(window, WelcomeCommand::Finish);
    assert_eq!(browser.state().workspace.tab_count(), 0);
    assert!(!shows_welcome(&browser, browser.window()));
}

#[test]
fn finishing_goes_back_to_the_tab_seen_before() {
    let mut browser = Browser::first_launch();
    let welcome = browser.active_tab().unwrap();
    let page = browser.open("https://example.com/");
    browser.activate(welcome);
    browser.send(WelcomeCommand::Finish);
    assert_eq!(browser.active_tab(), Some(page));
    assert_eq!(browser.engine().visible_pages(), [page]);
}
