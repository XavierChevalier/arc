//! The tab that was opened for a file, and has no page to show.

use super::*;
use solstice_application::features::tabs::TabCommand;
use solstice_domain::page::Disposition;

/// A tab on its way to an address that turns out to be a file.
fn open_file(browser: &mut Browser, name: &str) -> TabId {
    browser.send(TabCommand::Open {
        url: ADDRESS.into(),
        disposition: Disposition::NewTab,
    });
    let tab = browser.active_tab().unwrap();
    offer(browser, FILE, tab, name, "application/octet-stream");
    tab
}

fn is_open(browser: &Browser, tab: TabId) -> bool {
    browser.state().workspace.tab(tab).is_some()
}

#[test]
fn a_tab_that_only_brought_a_file_leaves_once_the_file_has_a_place() {
    let mut browser = Browser::new();
    let before = browser.open("https://example.com/");
    let tab = open_file(&mut browser, "report.pdf");
    assert!(is_open(&browser, tab), "the file has no place yet");
    answer_listing(&mut browser, &[]).unwrap();
    assert!(engine_requests(&mut browser).contains(&EngineRequest::Close { tab }));
    browser.report(EngineEvent::Closed { tab });
    assert!(!is_open(&browser, tab));
    assert!(browser.state().workspace.archive().is_empty());
    assert_eq!(browser.active_tab(), Some(before));
    assert_eq!(only(&browser).file_name, "report.pdf");
}

#[test]
fn a_tab_that_only_brought_a_file_leaves_when_the_file_is_refused() {
    let mut browser = Browser::new();
    let tab = open_file(&mut browser, "setup.sh");
    let prompt = browser.state().prompt_for(tab).unwrap().id;
    browser.send(PromptCommand {
        prompt,
        answer: Answer::Refuse,
    });
    browser.report(EngineEvent::Closed { tab });
    assert!(!is_open(&browser, tab));
}

#[test]
fn a_page_stays_after_it_gave_a_file() {
    let (mut browser, tab) = receiving();
    assert!(!engine_requests(&mut browser).contains(&EngineRequest::Close { tab }));
    assert!(is_open(&browser, tab));
}

#[test]
fn a_pinned_tab_stays_even_when_it_only_brings_a_file() {
    let mut browser = Browser::new();
    browser.send(TabCommand::Open {
        url: ADDRESS.into(),
        disposition: Disposition::NewTab,
    });
    let tab = browser.active_tab().unwrap();
    browser.send(TabCommand::TogglePin(tab.into()));
    offer(&mut browser, FILE, tab, "report.pdf", "application/pdf");
    answer_listing(&mut browser, &[]).unwrap();
    assert!(!engine_requests(&mut browser).contains(&EngineRequest::Close { tab }));
    assert!(is_open(&browser, tab));
}
