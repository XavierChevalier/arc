//! What each answer does.

use super::*;
use solstice_domain::permissions::{PermissionDecision, PermissionKind};

fn asks_to_open(tab: TabId, url: &str, user_gesture: bool) -> EngineEvent {
    asks_from(Some(SHOP), tab, url, user_gesture)
}

/// The site of the page under test.
const SHOP: &str = "https://shop.example";

fn asks_from(origin: Option<&str>, tab: TabId, url: &str, user_gesture: bool) -> EngineEvent {
    EngineEvent::ExternalProtocol {
        tab,
        url: url.into(),
        origin: origin.map(str::to_owned),
        user_gesture,
    }
}

fn asks_for(request: u64, tab: TabId, permissions: &[PermissionKind]) -> EngineEvent {
    EngineEvent::PermissionAsked {
        request: RequestId(request),
        tab,
        origin: "https://shop.example".into(),
        permissions: permissions.to_vec(),
        user_gesture: true,
    }
}

fn allowed(request: u64, allow: bool) -> EngineRequest {
    let request = RequestId(request);
    EngineRequest::AnswerPermission { request, allow }
}

#[test]
fn a_text_dialog_sends_what_was_typed_or_what_was_proposed() {
    let (mut browser, tab) = on_page();
    for (given, accept, text) in [
        (Answer::Text("maybe".into()), true, Some("maybe".into())),
        (Answer::Accept, true, Some("perhaps".into())),
        (Answer::Refuse, false, None),
    ] {
        browser.report(dialog(1, tab, DialogKind::Prompt));
        answer(&mut browser, tab, given);
        let request = RequestId(1);
        let expected = EngineRequest::AnswerDialog {
            request,
            accept,
            text,
        };
        assert_eq!(engine_requests(&mut browser), [expected]);
    }
}

#[test]
fn a_page_that_insists_can_be_silenced_until_it_is_left() {
    let (mut browser, tab) = on_page();
    browser.report(dialog(1, tab, DialogKind::Alert));
    answer(&mut browser, tab, Answer::RefuseAlways);
    browser.take_effects();
    browser.report(dialog(2, tab, DialogKind::Alert));
    assert!(browser.state().prompt_for(tab).is_none());
    let refused = EngineRequest::AnswerDialog {
        request: RequestId(2),
        accept: false,
        text: None,
    };
    assert_eq!(engine_requests(&mut browser), [refused]);
    browser.load(tab, "https://shop.example/thanks", "");
    browser.report(dialog(3, tab, DialogKind::Alert));
    assert!(browser.state().prompt_for(tab).is_some());
}

#[test]
fn silencing_a_page_leaves_the_others_alone() {
    let (mut browser, tab) = on_page();
    browser.report(dialog(1, tab, DialogKind::Alert));
    answer(&mut browser, tab, Answer::RefuseAlways);
    let other = browser.open("https://news.example/");
    browser.report(dialog(2, other, DialogKind::Alert));
    assert!(browser.state().prompt_for(other).is_some());
}

#[test]
fn a_login_reaches_the_server_and_a_refusal_too() {
    let (mut browser, tab) = on_page();
    let password = Secret::new("lovelace");
    let username = "ada".to_owned();
    let login = Answer::Login {
        username: username.clone(),
        password: password.clone(),
    };
    for (given, credentials) in [(login, Some((username, password))), (Answer::Refuse, None)] {
        browser.report(authentication(1, tab));
        answer(&mut browser, tab, given);
        let request = RequestId(1);
        let expected = EngineRequest::AnswerAuthentication {
            request,
            credentials,
        };
        assert_eq!(engine_requests(&mut browser), [expected]);
    }
}

#[test]
fn an_answer_for_this_time_is_not_remembered() {
    let (mut browser, tab) = on_page();
    for (given, allow) in [(Answer::Accept, true), (Answer::Refuse, false)] {
        browser.report(asks_for(1, tab, &[PermissionKind::Camera]));
        answer(&mut browser, tab, given);
        assert_eq!(engine_requests(&mut browser), [allowed(1, allow)]);
    }
}

#[test]
fn an_answer_for_good_is_not_asked_again() {
    for (given, allow) in [(Answer::AcceptAlways, true), (Answer::RefuseAlways, false)] {
        let (mut browser, tab) = on_page();
        let both = [PermissionKind::Camera, PermissionKind::Microphone];
        browser.report(asks_for(1, tab, &both));
        answer(&mut browser, tab, given);
        browser.take_effects();
        browser.report(asks_for(2, tab, &[PermissionKind::Microphone]));
        assert_eq!(engine_requests(&mut browser), [allowed(2, allow)]);
        let mut browser = browser.relaunch();
        let tab = browser.open(PAGE);
        browser.take_effects();
        browser.report(asks_for(3, tab, &both));
        assert_eq!(engine_requests(&mut browser), [allowed(3, allow)]);
    }
}

#[test]
fn sharing_the_screen_is_asked_every_time() {
    let (mut browser, tab) = on_page();
    browser.report(asks_for(1, tab, &[PermissionKind::ScreenCapture]));
    answer(&mut browser, tab, Answer::AcceptAlways);
    assert_eq!(engine_requests(&mut browser), [allowed(1, true)]);
    browser.report(asks_for(2, tab, &[PermissionKind::ScreenCapture]));
    assert!(browser.state().prompt_for(tab).is_some());
}

#[test]
fn an_answer_for_good_settles_the_same_question_in_other_tabs() {
    let (mut browser, first) = on_page();
    let second = browser.open(PAGE);
    browser.take_effects();
    browser.report(asks_for(1, first, &[PermissionKind::Geolocation]));
    browser.report(asks_for(2, second, &[PermissionKind::Geolocation]));
    answer(&mut browser, second, Answer::RefuseAlways);
    let answers = engine_requests(&mut browser);
    assert_eq!(answers, [allowed(2, false), allowed(1, false)]);
    assert!(browser.state().prompts.is_empty());
}

#[test]
fn another_application_opens_with_the_agreement_of_the_user() {
    let (mut browser, tab) = on_page();
    browser.report(asks_to_open(tab, "mailto:ada@shop.example", true));
    assert!(browser.take_system_requests().is_empty());
    let url = "mailto:ada@shop.example".to_owned();
    let question = PageQuestion::OpenApplication {
        url: url.clone(),
        origin: Some(SHOP.into()),
    };
    assert_eq!(pending(&browser, tab).question, question);
    answer(&mut browser, tab, Answer::Accept);
    let requests = browser.take_system_requests();
    assert_eq!(requests, [SystemRequest::OpenAddress(url)]);
    browser.report(asks_to_open(tab, "tel:555", true));
    assert!(browser.state().prompt_for(tab).is_some(), "once is once");
}

#[test]
fn a_site_may_always_open_other_applications() {
    let (mut browser, tab) = on_page();
    browser.report(asks_to_open(tab, "meet:one", true));
    answer(&mut browser, tab, Answer::AcceptAlways);
    browser.take_effects();
    browser.report(asks_to_open(tab, "meet:two", true));
    assert_eq!(
        browser.take_system_requests(),
        [SystemRequest::OpenAddress("meet:two".into())]
    );
    let other = browser.open("https://news.example/");
    let news = Some("https://news.example");
    browser.report(asks_from(news, other, "meet:three", true));
    assert!(browser.state().prompt_for(other).is_some());
}

/// An advertisement in a frame of the shop, or a page that sends the tab of the shop elsewhere.
#[test]
fn a_stranger_cannot_use_what_was_allowed_to_the_page_it_is_in() {
    let (mut browser, tab) = on_page();
    browser.report(asks_to_open(tab, "meet:one", true));
    answer(&mut browser, tab, Answer::AcceptAlways);
    browser.take_effects();
    for stranger in [Some("https://ads.example"), None] {
        browser.report(asks_from(stranger, tab, "meet:two", true));
        assert_eq!(browser.take_system_requests(), [], "{stranger:?}");
        let question = PageQuestion::OpenApplication {
            url: "meet:two".into(),
            origin: stranger.map(str::to_owned),
        };
        assert_eq!(pending(&browser, tab).question, question);
        answer(&mut browser, tab, Answer::RefuseAlways);
    }
    browser.report(asks_to_open(tab, "meet:three", true));
    let open = SystemRequest::OpenAddress("meet:three".into());
    let opened = browser.take_system_requests();
    assert_eq!(opened, [open], "the shop did nothing wrong");
}

#[test]
fn a_site_may_never_open_other_applications() {
    let (mut browser, tab) = on_page();
    browser.report(asks_to_open(tab, "meet:one", true));
    answer(&mut browser, tab, Answer::RefuseAlways);
    browser.report(asks_to_open(tab, "meet:two", true));
    assert!(browser.state().prompts.is_empty());
    assert!(browser.take_system_requests().is_empty());
    let grants = browser.documents().grants.clone();
    let decisions: Vec<_> = Vec::from(grants).iter().map(|g| g.decision).collect();
    assert_eq!(decisions, [PermissionDecision::Deny]);
}

#[test]
fn a_page_cannot_open_an_application_out_of_the_blue() {
    let (mut browser, tab) = on_page();
    browser.report(asks_to_open(tab, "meet:one", false));
    assert!(browser.state().prompts.is_empty());
    assert!(browser.take_system_requests().is_empty());
}

#[test]
fn clicking_twice_on_a_link_to_an_application_asks_once() {
    let (mut browser, tab) = on_page();
    browser.report(asks_to_open(tab, "meet:one", true));
    browser.report(asks_to_open(tab, "meet:one", true));
    assert_eq!(browser.state().prompts.len(), 1);
}

#[test]
fn a_page_without_a_site_cannot_open_an_application_by_itself() {
    let mut browser = Browser::new();
    let tab = browser.open("about:blank");
    browser.take_effects();
    browser.report(asks_to_open(tab, "meet:one", false));
    assert!(browser.state().prompts.is_empty());
    browser.report(asks_to_open(tab, "meet:one", true));
    assert_eq!(browser.state().prompts.len(), 1);
    assert!(browser.take_system_requests().is_empty());
}

#[test]
fn trusting_a_certificate_answers_no_other_question() {
    let (mut browser, first) = on_page();
    let second = browser.open("https://news.example/");
    browser.report(dialog(1, first, DialogKind::Confirm));
    browser.report(certificate(2, second, "https://news.example/", "aa"));
    browser.take_effects();
    answer(&mut browser, second, Answer::Accept);
    assert!(browser.state().prompt_for(first).is_some());
    let requests = engine_requests(&mut browser);
    let answers_dialog =
        |request: &EngineRequest| matches!(request, EngineRequest::AnswerDialog { .. });
    assert!(!requests.iter().any(answers_dialog), "{requests:?}");
}
