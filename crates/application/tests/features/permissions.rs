//! What sites may do, and what the panel of a site changes.

#![expect(
    clippy::unwrap_used,
    reason = "a test that goes wrong should stop at once"
)]

mod everywhere;

use crate::prompts::engine_requests;
use proptest::prelude::*;
use solstice_application::effect::SystemRequest;
use solstice_application::features::permissions::SiteCommand;
use solstice_application::features::prompts::{Answer, PromptCommand};
use solstice_application::features::toasts::Message;
use solstice_application::features::windows::WindowCommand;
use solstice_application::ports::engine::{EngineEvent, EngineRequest, RequestId};
use solstice_application::ports::storage::DocumentKey;
use solstice_application::state::Overlay;
use solstice_application::{Command, Documents, Effect};
use solstice_domain::ids::{ProfileId, TabId};
use solstice_domain::permissions::{PermissionDecision, PermissionKind};
use solstice_domain::settings::Settings;
use solstice_domain::time::{DAY, HOUR};
use solstice_testkit::browser::Browser;

const PAGE: &str = "https://maps.example/paris";
const ORIGIN: &str = "https://maps.example";

fn on_page(url: &str) -> (Browser, TabId) {
    let mut browser = Browser::new();
    let tab = browser.open(url);
    browser.take_effects();
    (browser, tab)
}

fn ask(browser: &mut Browser, tab: TabId, permission: PermissionKind, user_gesture: bool) {
    let origin = browser.state().address(tab).unwrap().to_owned();
    let origin = solstice_domain::web_address::origin_of(&origin).unwrap_or(origin);
    browser.report(EngineEvent::PermissionAsked {
        request: RequestId(1),
        tab,
        origin,
        permissions: vec![permission],
        user_gesture,
    });
}

fn answers(browser: &mut Browser) -> Vec<bool> {
    let requests = engine_requests(browser).into_iter();
    requests
        .filter_map(|request| match request {
            EngineRequest::AnswerPermission { allow, .. } => Some(allow),
            _ => None,
        })
        .collect()
}

/// The profile of what is on screen.
fn profile(browser: &Browser) -> ProfileId {
    browser.state().active_profile(browser.window()).unwrap()
}

/// Decides for the site on screen, in its profile.
fn set(browser: &mut Browser, permission: PermissionKind, decision: Option<PermissionDecision>) {
    let profile = profile(browser);
    browser.send(SiteCommand::SetPermission {
        profile,
        origin: ORIGIN.into(),
        permission,
        decision,
    });
}

#[test]
fn a_secure_page_asks_the_user() {
    let (mut browser, tab) = on_page(PAGE);
    ask(&mut browser, tab, PermissionKind::Geolocation, false);
    assert!(answers(&mut browser).is_empty());
    assert!(browser.state().prompt_for(tab).is_some());
}

#[test]
fn a_page_anyone_could_have_altered_is_refused_without_a_word() {
    let (mut browser, tab) = on_page("http://maps.example/");
    ask(&mut browser, tab, PermissionKind::Geolocation, true);
    assert_eq!(answers(&mut browser), [false]);
    assert!(browser.state().prompts.is_empty());
}

#[test]
fn a_page_that_asks_for_notifications_as_soon_as_it_opens_is_refused_without_a_word() {
    let (mut browser, tab) = on_page(PAGE);
    ask(&mut browser, tab, PermissionKind::Notifications, false);
    assert_eq!(answers(&mut browser), [false]);
    ask(&mut browser, tab, PermissionKind::Notifications, true);
    assert!(browser.state().prompt_for(tab).is_some());
}

#[test]
fn the_panel_decides_for_the_next_questions() {
    let (mut browser, tab) = on_page(PAGE);
    set(
        &mut browser,
        PermissionKind::Camera,
        Some(PermissionDecision::Allow),
    );
    ask(&mut browser, tab, PermissionKind::Camera, false);
    assert_eq!(answers(&mut browser), [true]);
    set(
        &mut browser,
        PermissionKind::Camera,
        Some(PermissionDecision::Deny),
    );
    ask(&mut browser, tab, PermissionKind::Camera, false);
    assert_eq!(answers(&mut browser), [false]);
    set(&mut browser, PermissionKind::Camera, None);
    ask(&mut browser, tab, PermissionKind::Camera, false);
    assert!(browser.state().prompt_for(tab).is_some());
}

#[test]
fn deciding_in_the_panel_also_answers_the_question_on_screen() {
    let (mut browser, tab) = on_page(PAGE);
    ask(&mut browser, tab, PermissionKind::Camera, false);
    set(
        &mut browser,
        PermissionKind::Camera,
        Some(PermissionDecision::Deny),
    );
    assert_eq!(answers(&mut browser), [false]);
    assert!(browser.state().prompts.is_empty());
}

#[test]
fn a_site_can_be_forgotten() {
    let (mut browser, _) = on_page(PAGE);
    set(
        &mut browser,
        PermissionKind::Camera,
        Some(PermissionDecision::Allow),
    );
    set(
        &mut browser,
        PermissionKind::Geolocation,
        Some(PermissionDecision::Deny),
    );
    assert_eq!(Vec::from(browser.documents().grants.clone()).len(), 2);
    let profile = profile(&browser);
    let origin = ORIGIN.into();
    browser.send(SiteCommand::ResetPermissions { profile, origin });
    assert!(Vec::from(browser.documents().grants.clone()).is_empty());
}

#[test]
fn what_is_decided_in_a_private_window_is_never_written_down() {
    let mut browser = Browser::new();
    browser.send(WindowCommand::NewPrivate);
    let tab = browser.open(PAGE);
    ask(&mut browser, tab, PermissionKind::Camera, true);
    let prompt = browser.state().prompt_for(tab).unwrap().id;
    let answer = Answer::AcceptAlways;
    browser.send(PromptCommand { prompt, answer });
    browser.take_effects();
    ask(&mut browser, tab, PermissionKind::Camera, true);
    assert_eq!(answers(&mut browser), [true], "remembered in the window");
    browser.send(WindowCommand::Close);
    let tab = browser.open(PAGE);
    set(
        &mut browser,
        PermissionKind::Geolocation,
        Some(PermissionDecision::Deny),
    );
    let written = Vec::from(browser.documents().grants.clone());
    assert_eq!(written.len(), 1, "{written:?}");
    assert_eq!(written[0].permission, PermissionKind::Geolocation);
    browser.take_effects();
    ask(&mut browser, tab, PermissionKind::Camera, true);
    assert!(answers(&mut browser).is_empty());
}

#[test]
fn the_panel_opens_on_a_site_and_closes() {
    let (mut browser, _) = on_page(PAGE);
    browser.send(SiteCommand::TogglePanel);
    assert_eq!(browser.window().overlay, Some(Overlay::SitePanel));
    browser.send(SiteCommand::TogglePanel);
    assert_eq!(browser.window().overlay, None);
}

#[test]
fn a_page_of_the_browser_has_no_panel() {
    let mut browser = Browser::new();
    browser.send(solstice_application::features::tabs::TabCommand::Open {
        url: "solstice://settings/general".into(),
        disposition: solstice_domain::page::Disposition::NewTab,
    });
    browser.send(SiteCommand::TogglePanel);
    assert_eq!(browser.window().overlay, None);
}

#[test]
fn lifting_the_protection_of_a_site_loads_it_again_without_it() {
    let (mut browser, tab) = on_page(PAGE);
    let protection = |on| SiteCommand::SetProtection {
        host: "maps.example".into(),
        on,
    };
    browser.send(protection(false));
    assert_eq!(
        browser.engine().policy().tracker_exceptions,
        ["maps.example"]
    );
    let requests = engine_requests(&mut browser);
    let policy = requests
        .iter()
        .position(|r| matches!(r, EngineRequest::SetNetworkPolicy(_)));
    let ignore_cache = true;
    let reload = EngineRequest::Reload { tab, ignore_cache };
    let reload = requests.iter().position(|request| *request == reload);
    assert!(policy.unwrap() < reload.unwrap(), "{requests:?}");
    browser.send(protection(true));
    assert!(browser.engine().policy().tracker_exceptions.is_empty());
}

#[test]
fn protection_lifted_in_a_private_window_is_written_nowhere_and_ends_with_it() {
    let mut browser = Browser::new();
    browser.open("https://news.example/");
    browser.send(WindowCommand::NewPrivate);
    browser.open(PAGE);
    let host = "maps.example".to_owned();
    browser.send(SiteCommand::SetProtection { host, on: false });
    assert_eq!(
        browser.engine().policy().tracker_exceptions,
        ["maps.example"]
    );
    let written = format!("{:?}", browser.documents());
    assert!(!written.contains("maps.example"), "{written}");
    browser.send(WindowCommand::Close);
    assert!(browser.engine().policy().tracker_exceptions.is_empty());
}

#[test]
fn an_answer_that_is_taken_back_also_leaves_the_previous_copy() {
    let (mut browser, _) = on_page(PAGE);
    let camera = PermissionKind::Camera;
    set(&mut browser, camera, Some(PermissionDecision::Allow));
    browser.take_effects();
    set(&mut browser, camera, None);
    assert_eq!(
        browser.take_effects().last(),
        Some(&Effect::ForgetPrevious(DocumentKey::Permissions))
    );
}

proptest! {
    #[test]
    fn protection_ends_up_as_asked(
        before in prop::collection::vec("(a\\.|b\\.)?(shop|news)\\.example", 0..4),
        host in "(a\\.|b\\.)?(shop|news)\\.example",
        on: bool,
    ) {
        let settings = Settings { tracker_exceptions: before, ..Settings::default() };
        let mut browser = Browser::with_documents(Documents { settings, ..Documents::default() });
        browser.open(&format!("https://{host}/"));
        browser.send(SiteCommand::SetProtection { host: host.clone(), on });
        let exceptions = &browser.engine().policy().tracker_exceptions;
        let lifted = exceptions.iter().any(|exception| {
            host == *exception || host.ends_with(&format!(".{exception}"))
        });
        prop_assert_eq!(lifted, !on);
    }
}

#[test]
fn clearing_a_site_forgets_its_data_and_loads_it_again() {
    let (mut browser, tab) = on_page(PAGE);
    let profile = browser.state().workspace.profiles()[0].id;
    browser.send(SiteCommand::ClearData(ORIGIN.into()));
    assert_eq!(
        engine_requests(&mut browser),
        [
            EngineRequest::ClearData {
                profile,
                origin: Some(ORIGIN.into()),
                cookies: true,
                cache: false,
            },
            EngineRequest::Reload {
                tab,
                ignore_cache: true
            },
        ]
    );
    assert_eq!(browser.window().toasts[0].message, Message::DataCleared);
}

#[test]
fn clearing_another_site_leaves_the_page_alone() {
    let (mut browser, _) = on_page(PAGE);
    browser.send(SiteCommand::ClearData("https://news.example".into()));
    let requests = engine_requests(&mut browser);
    assert!(matches!(
        requests.as_slice(),
        [EngineRequest::ClearData { .. }]
    ));
}

fn refreshes(browser: &mut Browser) -> usize {
    let requests = browser.take_system_requests().into_iter();
    requests
        .filter(|request| *request == SystemRequest::RefreshFilters)
        .count()
}

#[test]
fn the_filter_lists_are_refreshed_at_start_then_every_few_days() {
    let mut browser = Browser::new();
    assert_eq!(refreshes(&mut browser), 1);
    browser.advance(HOUR);
    assert_eq!(refreshes(&mut browser), 0);
    browser.advance(4 * DAY);
    assert_eq!(refreshes(&mut browser), 1);
    browser.advance(HOUR);
    assert_eq!(refreshes(&mut browser), 0);
}

#[test]
fn no_filter_list_is_fetched_when_trackers_are_not_blocked() {
    let settings = Settings {
        block_trackers: false,
        ..Settings::default()
    };
    let documents = Documents {
        settings,
        ..Documents::default()
    };
    let mut browser = Browser::with_documents(documents);
    browser.advance(4 * DAY);
    assert_eq!(refreshes(&mut browser), 0);
    browser.arrange(|state| state.settings.block_trackers = true);
    browser.advance(1);
    assert_eq!(refreshes(&mut browser), 1);
}

#[test]
fn escape_closes_the_panel() {
    let (mut browser, _) = on_page(PAGE);
    browser.send(SiteCommand::TogglePanel);
    browser.send(Command::Dismiss);
    assert_eq!(browser.window().overlay, None);
}
