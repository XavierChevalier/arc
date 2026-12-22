//! What is written down of the places the user goes to.

use super::PAGE;
use solstice_application::Effect;
use solstice_application::effect::HistoryRequest;
use solstice_application::features::browsing::PageCommand;
use solstice_application::features::tabs::TabCommand;
use solstice_application::features::windows::WindowCommand;
use solstice_application::ports::engine::EngineEvent;
use solstice_application::ports::storage::PageDetails;
use solstice_domain::ids::TabId;
use solstice_domain::page::ConnectionSecurity;
use solstice_testkit::browser::{Browser, START};

fn history(browser: &mut Browser) -> Vec<HistoryRequest> {
    let effects = browser.take_effects().into_iter();
    effects
        .filter_map(|effect| match effect {
            Effect::History(request) => Some(request),
            _ => None,
        })
        .collect()
}

/// The addresses recorded since the last call.
fn visits(browser: &mut Browser) -> Vec<String> {
    let requests = history(browser).into_iter();
    requests
        .filter_map(|request| match request {
            HistoryRequest::Record(visit) => Some(visit.url),
            _ => None,
        })
        .collect()
}

fn navigate(browser: &mut Browser, tab: TabId, url: &str, in_page: bool) {
    browser.report(EngineEvent::Navigated {
        tab,
        url: url.into(),
        in_page,
        security: ConnectionSecurity::Secure,
    });
}

#[test]
fn a_visit_is_recorded_then_described_when_the_page_tells_more() {
    let mut browser = Browser::new();
    let profile = browser.state().workspace.profiles()[0].id;
    let tab = browser.open_titled(PAGE, "Example");
    let icon = Some(String::from("https://example.com/icon.png"));
    browser.report(EngineEvent::FaviconChanged {
        tab,
        url: icon.clone(),
    });
    let requests = history(&mut browser);
    let [HistoryRequest::Record(visit), rest @ ..] = &requests[..] else {
        panic!("no visit first: {requests:?}");
    };
    assert_eq!(
        (visit.url.as_str(), visit.profile, visit.at),
        (PAGE, profile, START)
    );
    let describe = |title: Option<&str>, favicon| HistoryRequest::Describe {
        profile,
        url: PAGE.into(),
        details: PageDetails {
            title: title.map(Into::into),
            favicon,
        },
    };
    assert_eq!(
        rest,
        [describe(Some("Example"), None), describe(None, icon)]
    );
}

#[test]
fn private_pages_leave_no_trace() {
    let mut browser = Browser::new();
    browser.send(WindowCommand::NewPrivate);
    let tab = browser.open_titled("https://secret.example/", "Secret");
    navigate(&mut browser, tab, "https://secret.example/more", false);
    let url = Some("https://secret.example/icon.png".into());
    browser.report(EngineEvent::FaviconChanged { tab, url });
    assert_eq!(history(&mut browser), []);
}

#[test]
fn moving_inside_a_document_or_reloading_it_is_not_another_visit() {
    let mut browser = Browser::new();
    let tab = browser.open(PAGE);
    assert_eq!(visits(&mut browser), [PAGE]);
    navigate(&mut browser, tab, "https://example.com/#part", true);
    navigate(&mut browser, tab, "https://example.com/#part", false);
    assert_eq!(visits(&mut browser), Vec::<String>::new());
}

#[test]
fn an_address_changed_by_a_script_is_a_visit() {
    let mut browser = Browser::new();
    let tab = browser.open(PAGE);
    browser.take_effects();
    navigate(&mut browser, tab, "https://example.com/album/2", true);
    assert_eq!(visits(&mut browser), ["https://example.com/album/2"]);
}

#[test]
fn passwords_written_in_an_address_are_not_kept() {
    let mut browser = Browser::new();
    browser.open("https://ada:secret@example.com/");
    assert_eq!(visits(&mut browser), [PAGE]);
}

#[test]
fn a_page_that_could_not_be_reached_was_not_visited() {
    let mut browser = Browser::new();
    let tab = browser.open(PAGE);
    browser.take_effects();
    browser.report(EngineEvent::LoadFailed {
        tab,
        code: -105,
        name: "ERR_NAME_NOT_RESOLVED".into(),
        url: "https://nowhere.example/".into(),
    });
    let title = "nowhere.example".into();
    browser.report(EngineEvent::TitleChanged { tab, title });
    assert_eq!(history(&mut browser), []);
}

#[test]
fn a_tab_that_wakes_up_is_not_visited_again() {
    let mut browser = Browser::new();
    let tab = browser.open_titled(PAGE, "Example");
    browser.open("https://example.org/");
    browser.send(TabCommand::Unload(tab));
    browser.take_effects();
    browser.activate(tab);
    browser.load(tab, PAGE, "");
    assert_eq!(visits(&mut browser), Vec::<String>::new());
}

#[test]
fn following_a_link_from_a_tab_that_woke_up_is_a_visit() {
    let mut browser = Browser::new();
    let tab = browser.open_titled(PAGE, "Example");
    let mut browser = browser.relaunch();
    browser.load(tab, PAGE, "Example");
    browser.take_effects();
    let url = String::from("https://example.com/next");
    browser.send(solstice_application::Command::Page(
        tab,
        PageCommand::Navigate(url.clone()),
    ));
    browser.load(tab, &url, "Next");
    assert_eq!(visits(&mut browser), [url]);
}
