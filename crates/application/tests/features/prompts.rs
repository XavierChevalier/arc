//! Questions of pages: each one reaches the user when it should, and the engine hears one answer.

#![expect(
    clippy::expect_used,
    reason = "a test that goes wrong should stop at once"
)]

mod answers;

use solstice_application::Effect;
use solstice_application::effect::SystemRequest;
use solstice_application::features::prompts::{
    Answer, Departure, PageQuestion, Prompt, PromptCommand,
};
use solstice_application::ports::engine::{
    CertificateSummary, DialogKind, EngineEvent, EngineRequest, FileChoice, RequestId, Secret,
};
use solstice_application::ports::system::{FileDialogKind, FileFilter, SystemEvent};
use solstice_domain::ids::TabId;
use solstice_testkit::browser::Browser;

const PAGE: &str = "https://shop.example/basket";

pub(super) fn engine_requests(browser: &mut Browser) -> Vec<EngineRequest> {
    browser.take_engine_requests()
}

/// A browser on a page, with nothing left to say.
fn on_page() -> (Browser, TabId) {
    let mut browser = Browser::new();
    let tab = browser.open(PAGE);
    browser.take_effects();
    (browser, tab)
}

fn dialog(request: u64, tab: TabId, kind: DialogKind) -> EngineEvent {
    EngineEvent::DialogAsked {
        request: RequestId(request),
        tab,
        kind,
        origin: "https://shop.example".into(),
        message: "Really?".into(),
        default_text: "perhaps".into(),
    }
}

fn certificate(request: u64, tab: TabId, url: &str, fingerprint: &str) -> EngineEvent {
    EngineEvent::CertificateRejected {
        request: RequestId(request),
        tab,
        url: url.into(),
        name: "ERR_CERT_DATE_INVALID".into(),
        certificate: Some(CertificateSummary {
            subject: "shop.example".into(),
            issuer: "Example Authority".into(),
            valid_until: 1_700_000_000,
            fingerprint: fingerprint.into(),
        }),
    }
}

fn authentication(request: u64, tab: TabId) -> EngineEvent {
    EngineEvent::AuthenticationAsked {
        request: RequestId(request),
        tab,
        url: PAGE.into(),
        embedded: false,
        host: "shop.example:443".into(),
        realm: "Staff".into(),
        proxy: false,
    }
}

fn leave(request: u64, tab: TabId) -> EngineEvent {
    let request = RequestId(request);
    EngineEvent::LeavePageAsked { request, tab }
}

fn pending(browser: &Browser, tab: TabId) -> Prompt {
    let prompt = browser.state().prompt_for(tab);
    prompt.expect("a question waits").clone()
}

fn answer(browser: &mut Browser, tab: TabId, answer: Answer) {
    let prompt = pending(browser, tab).id;
    browser.send(PromptCommand { prompt, answer });
}

#[test]
fn a_question_is_answered_once() {
    let (mut browser, tab) = on_page();
    browser.report(dialog(1, tab, DialogKind::Confirm));
    let prompt = pending(&browser, tab).id;
    for _ in 0..2 {
        let answer = Answer::Accept;
        browser.send(PromptCommand { prompt, answer });
    }
    let accepted = EngineRequest::AnswerDialog {
        request: RequestId(1),
        accept: true,
        text: None,
    };
    assert_eq!(engine_requests(&mut browser), [accepted]);
    assert!(browser.state().prompts.is_empty());
}

#[test]
fn leaving_a_page_is_decided_before_what_else_it_asks() {
    let (mut browser, tab) = on_page();
    browser.report(authentication(1, tab));
    browser.report(leave(2, tab));
    let decision = pending(&browser, tab).question;
    assert!(matches!(decision, PageQuestion::LeavePage { .. }));
    answer(&mut browser, tab, Answer::Refuse);
    let rest = pending(&browser, tab).question;
    assert!(
        matches!(rest, PageQuestion::Authentication { .. }),
        "{rest:?}"
    );
}

#[test]
fn questions_of_a_page_come_one_after_the_other() {
    let (mut browser, tab) = on_page();
    browser.report(dialog(1, tab, DialogKind::Alert));
    browser.report(authentication(2, tab));
    let first = pending(&browser, tab);
    assert!(matches!(first.question, PageQuestion::Dialog { .. }));
    answer(&mut browser, tab, Answer::Accept);
    let second = pending(&browser, tab);
    assert!(matches!(
        second.question,
        PageQuestion::Authentication { .. }
    ));
}

#[test]
fn a_question_of_a_tab_in_the_background_waits_there() {
    let (mut browser, tab) = on_page();
    let front = browser.open("https://news.example/");
    browser.take_effects();
    browser.report(dialog(1, tab, DialogKind::Alert));
    assert_eq!(browser.active_tab(), Some(front), "nobody is interrupted");
    assert!(browser.state().prompt_for(front).is_none());
    assert!(browser.state().prompt_for(tab).is_some());
    assert_eq!(engine_requests(&mut browser), []);
}

#[test]
fn a_page_that_leaves_takes_its_questions_with_it() {
    let (mut browser, tab) = on_page();
    browser.report(dialog(1, tab, DialogKind::Confirm));
    browser.report(authentication(2, tab));
    browser.load(tab, "https://other.example/", "");
    assert!(browser.state().prompts.is_empty());
    let refused = [
        EngineRequest::AnswerDialog {
            request: RequestId(1),
            accept: false,
            text: None,
        },
        EngineRequest::AnswerAuthentication {
            request: RequestId(2),
            credentials: None,
        },
    ];
    assert_eq!(engine_requests(&mut browser), refused);
}

#[test]
fn moving_inside_a_page_does_not_drop_its_questions() {
    let (mut browser, tab) = on_page();
    browser.report(dialog(1, tab, DialogKind::Confirm));
    browser.report(EngineEvent::Navigated {
        tab,
        url: format!("{PAGE}#total"),
        in_page: true,
        security: solstice_domain::page::ConnectionSecurity::Secure,
    });
    assert!(browser.state().prompt_for(tab).is_some());
}

#[test]
fn a_page_that_crashes_closes_or_fails_to_load_takes_its_questions_with_it() {
    for last_words in [
        |tab| EngineEvent::Crashed { tab },
        |tab| EngineEvent::Closed { tab },
        |tab| EngineEvent::LoadFailed {
            tab,
            code: -106,
            name: "ERR_INTERNET_DISCONNECTED".into(),
            url: "https://bank.example/".into(),
        },
    ] {
        let (mut browser, tab) = on_page();
        browser.report(dialog(1, tab, DialogKind::Confirm));
        browser.report(last_words(tab));
        assert!(browser.state().prompts.is_empty());
    }
}

#[test]
fn unloading_a_tab_refuses_its_questions() {
    let (mut browser, tab) = on_page();
    browser.report(authentication(1, tab));
    browser.arrange(|state| {
        state.pages.remove(&tab);
    });
    browser.advance(1_000);
    let credentials = None;
    let request = RequestId(1);
    let refused = EngineRequest::AnswerAuthentication {
        request,
        credentials,
    };
    assert!(engine_requests(&mut browser).contains(&refused));
}

#[test]
fn a_certificate_accepted_once_is_accepted_until_the_end_of_the_session() {
    let (mut browser, tab) = on_page();
    browser.report(certificate(1, tab, PAGE, "AA:BB"));
    answer(&mut browser, tab, Answer::Accept);
    let proceed = |request| EngineRequest::AnswerCertificate {
        request: RequestId(request),
        proceed: true,
    };
    assert_eq!(engine_requests(&mut browser), [proceed(1)]);
    let other = browser.open("https://news.example/");
    browser.take_effects();
    browser.report(certificate(2, other, "https://shop.example/help", "AA:BB"));
    assert_eq!(engine_requests(&mut browser), [proceed(2)]);
    let mut browser = browser.relaunch();
    let tab = browser.open(PAGE);
    browser.report(certificate(3, tab, PAGE, "AA:BB"));
    assert!(browser.state().prompt_for(tab).is_some());
}

#[test]
fn another_certificate_or_another_site_is_another_question() {
    let (mut browser, tab) = on_page();
    browser.report(certificate(1, tab, PAGE, "AA:BB"));
    answer(&mut browser, tab, Answer::Accept);
    for (url, fingerprint) in [(PAGE, "CC:DD"), ("https://bank.example/", "AA:BB")] {
        browser.report(certificate(2, tab, url, fingerprint));
        answer(&mut browser, tab, Answer::Refuse);
    }
}

#[test]
fn a_certificate_accepted_in_one_tab_answers_the_others() {
    let (mut browser, first) = on_page();
    let second = browser.open(PAGE);
    browser.take_effects();
    browser.report(certificate(1, first, PAGE, "AA:BB"));
    browser.report(certificate(2, second, PAGE, "AA:BB"));
    answer(&mut browser, second, Answer::Accept);
    assert_eq!(engine_requests(&mut browser).len(), 2);
    assert!(browser.state().prompts.is_empty());
}

#[test]
fn a_tab_that_objects_to_being_closed_comes_to_the_front() {
    let (mut browser, tab) = on_page();
    browser.open("https://news.example/");
    browser.arrange(|state| state.pages.get_mut(&tab).unwrap().closing = true);
    browser.report(leave(1, tab));
    assert_eq!(browser.active_tab(), Some(tab));
    let question = pending(&browser, tab).question;
    let request = RequestId(1);
    let departure = Departure::Tab;
    assert_eq!(question, PageQuestion::LeavePage { request, departure });
}

#[test]
fn staying_on_a_page_gives_up_closing_its_tab() {
    let (mut browser, tab) = on_page();
    browser.arrange(|state| state.pages.get_mut(&tab).unwrap().closing = true);
    browser.report(leave(1, tab));
    answer(&mut browser, tab, Answer::Refuse);
    assert!(!browser.state().page(tab).unwrap().closing);
    let (request, leave) = (RequestId(1), false);
    assert_eq!(
        engine_requests(&mut browser),
        [EngineRequest::AnswerLeavePage { request, leave }]
    );
}

#[test]
fn a_page_chooses_files_through_the_dialog_of_the_system() {
    let (mut browser, tab) = on_page();
    browser.report(EngineEvent::FilesAsked {
        request: RequestId(1),
        tab,
        choice: FileChoice::Several,
        extensions: vec![".png".into(), ".jpg".into()],
    });
    let requests = browser.take_system_requests();
    let [SystemRequest::ShowDialog { ask, dialog }] = requests.as_slice() else {
        panic!("{requests:?}");
    };
    assert_eq!(dialog.kind, FileDialogKind::OpenFiles);
    let filter = FileFilter {
        name: "*.png, *.jpg".into(),
        extensions: vec!["png".into(), "jpg".into()],
    };
    assert_eq!(dialog.filters, [filter]);
    let paths = vec!["/home/ada/cat.png".into()];
    browser.system(SystemEvent::FilesChosen {
        ask: *ask,
        paths: paths.clone(),
    });
    let request = RequestId(1);
    assert_eq!(
        engine_requests(&mut browser),
        [EngineRequest::AnswerFiles { request, paths }]
    );
}

#[test]
fn a_page_out_of_sight_cannot_open_a_file_dialog() {
    let (mut browser, tab) = on_page();
    browser.open("https://news.example/");
    browser.take_effects();
    browser.report(EngineEvent::FilesAsked {
        request: RequestId(1),
        tab,
        choice: FileChoice::One,
        extensions: Vec::new(),
    });
    let (request, paths) = (RequestId(1), Vec::new());
    let refused = Effect::Engine(EngineRequest::AnswerFiles { request, paths });
    assert_eq!(browser.take_effects(), [refused]);
}

#[test]
fn no_secret_can_be_read_in_what_is_logged() {
    let (mut browser, tab) = on_page();
    browser.report(authentication(1, tab));
    let login = PromptCommand {
        prompt: pending(&browser, tab).id,
        answer: Answer::Login {
            username: "ada".into(),
            password: Secret::new("hunter2"),
        },
    };
    assert!(!format!("{login:?}").contains("hunter2"));
    browser.send(login);
    let logged = format!("{:?}", engine_requests(&mut browser));
    assert!(logged.contains("ada") && !logged.contains("hunter2"));
}

#[test]
fn a_filter_names_a_few_extensions_and_keeps_them_all() {
    let (mut browser, tab) = on_page();
    let accepted = [".png", ".jpg", ".", ".gif", ".webp", ".avif", ".bmp"];
    browser.report(EngineEvent::FilesAsked {
        request: RequestId(1),
        tab,
        choice: FileChoice::One,
        extensions: accepted.map(str::to_owned).to_vec(),
    });
    let requests = browser.take_system_requests();
    let [SystemRequest::ShowDialog { dialog, .. }] = requests.as_slice() else {
        panic!("{requests:?}");
    };
    let expected = ["png", "jpg", "gif", "webp", "avif", "bmp"];
    assert_eq!(dialog.filters[0].extensions, expected);
    let name = "*.png, *.jpg, *.gif, *.webp, \u{2026}";
    assert_eq!(dialog.filters[0].name, name);
}
