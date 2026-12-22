//! Questions of pages: who asks, what is at stake, and which answer comes first.

#![expect(clippy::panic, reason = "a test that goes wrong should stop at once")]

mod certificate;
mod fields;
mod golden;
mod speech;

use crate::stage::situations::{ask, reading, split};
use crate::support::{Screen, screen};
use solstice_application::Command;
use solstice_application::features::prompts::{Answer, Departure, PageQuestion};
use solstice_application::ports::engine::{RequestId, Secret};
use solstice_domain::ids::{DownloadId, PromptId};
use solstice_domain::permissions::PermissionKind;
use solstice_domain::workspace::SplitSide;
use solstice_testkit::browser::Browser;
use solstice_ui::prelude::{Key, Role};
use solstice_ui::testing::{button, label, role};

const REQUEST: RequestId = RequestId(1);

fn asked(question: PageQuestion) -> (Screen, PromptId) {
    let (mut browser, tab) = reading();
    let id = ask(&mut browser, tab, question);
    let mut screen = screen(browser);
    screen.settle();
    (screen, id)
}

fn title(screen: &Screen) -> String {
    screen.find(role(Role::AlertDialog)).name
}

/// The answer that a gesture gives to a question, which then leaves.
fn given(question: PageQuestion, gesture: impl FnOnce(&mut Screen)) -> Answer {
    let (mut screen, prompt) = asked(question);
    gesture(&mut screen);
    let messages = screen.take_messages();
    screen.settle();
    assert!(!screen.exists(role(Role::AlertDialog)), "it was answered");
    match messages.as_slice() {
        [Command::Prompt(sent)] if sent.prompt == prompt => sent.answer.clone(),
        other => panic!("not one answer: {other:?}"),
    }
}

/// The answer behind a button.
fn behind(question: PageQuestion, name: &str) -> Answer {
    given(question, |screen| screen.click(button(name)))
}

fn on_enter(question: PageQuestion) -> Answer {
    given(question, |screen| {
        screen.press_key(Key::Enter);
    })
}

fn on_escape(question: PageQuestion) -> Answer {
    given(question, |screen| {
        screen.press_key(Key::Escape);
    })
}

fn permission(permissions: Vec<PermissionKind>) -> PageQuestion {
    PageQuestion::Permission {
        request: REQUEST,
        origin: "https://meet.example.com".into(),
        permissions,
    }
}

fn dangerous_file(file_name: &str) -> PageQuestion {
    PageQuestion::DangerousDownload {
        download: DownloadId(1),
        file_name: file_name.into(),
    }
}

fn save_password(username: &str, update: bool) -> PageQuestion {
    PageQuestion::SavePassword {
        origin: "https://example.com".into(),
        username: username.into(),
        password: Secret::new("open sesame"),
        update,
    }
}

fn open_application() -> PageQuestion {
    PageQuestion::OpenApplication {
        url: "mailto:ada@example.com".into(),
        origin: Some("https://example.com".into()),
    }
}

fn leave(departure: Departure) -> PageQuestion {
    let request = REQUEST;
    PageQuestion::LeavePage { request, departure }
}

/// The questions whose positive answer can be regretted.
fn risky() -> [PageQuestion; 6] {
    [
        permission(vec![PermissionKind::Camera]),
        permission(vec![PermissionKind::ScreenCapture]),
        leave(Departure::Elsewhere),
        open_application(),
        dangerous_file("setup.exe"),
        certificate::expired(),
    ]
}

#[test]
fn a_permission_names_the_site_and_what_it_wants() {
    let wishes = vec![PermissionKind::Camera, PermissionKind::Microphone];
    let (screen, _) = asked(permission(wishes));
    assert_eq!(title(&screen), "meet.example.com would like to");
    assert!(screen.exists("use your camera") && screen.exists("use your microphone"));
}

#[test]
fn a_permission_can_be_given_or_refused_once_or_for_good() {
    let expected = [
        ("Allow this time", Answer::Accept),
        ("Always allow", Answer::AcceptAlways),
        ("Not now", Answer::Refuse),
        ("Never allow", Answer::RefuseAlways),
    ];
    for (name, answer) in expected {
        let question = permission(vec![PermissionKind::Camera]);
        assert_eq!(behind(question, name), answer, "{name}");
    }
}

/// The first of four pages side by side asks something.
fn asking_in_a_narrow_pane(question: PageQuestion) -> Browser {
    let pages = ["a", "b", "c", "d"].map(|name| format!("https://{name}.example/"));
    let pages: Vec<_> = pages.iter().map(|url| (url.as_str(), "Page")).collect();
    let (mut browser, tabs) = split(SplitSide::Right, &pages);
    ask(&mut browser, tabs[0], question);
    browser
}

#[test]
fn in_a_narrow_pane_answers_go_one_above_the_other() {
    let question = permission(vec![PermissionKind::Camera]);
    let mut screen = screen(asking_in_a_narrow_pane(question));
    screen.settle();
    let sheet = screen.bounds(role(Role::AlertDialog));
    let answers = ["Not now", "Allow this time", "Never allow", "Always allow"];
    let answers = answers.map(|name| screen.bounds(button(name)));
    for pair in answers.windows(2) {
        assert!(pair[0].y + pair[0].height <= pair[1].y, "{answers:?}");
    }
    for answer in answers {
        assert!(answer.x > sheet.x && answer.x + answer.width < sheet.x + sheet.width);
    }
}

#[test]
fn a_permission_asked_each_time_cannot_be_given_for_good() {
    let (screen, _) = asked(permission(vec![PermissionKind::ScreenCapture]));
    assert!(screen.exists(button("Allow this time")));
    assert!(!screen.exists(button("Always allow")));
}

#[test]
fn the_answer_of_a_hurried_enter_never_hurts() {
    for question in risky() {
        let told = format!("{question:?}");
        assert_eq!(on_enter(question), Answer::Refuse, "{told}");
    }
}

#[test]
fn escape_refuses() {
    for question in risky() {
        let told = format!("{question:?}");
        assert_eq!(on_escape(question), Answer::Refuse, "{told}");
    }
}

#[test]
fn leaving_a_page_says_what_may_be_lost() {
    for (departure, question, action) in [
        (Departure::Elsewhere, "Leave this page?", "Leave"),
        (Departure::Tab, "Close this tab?", "Close tab"),
        (Departure::Window, "Close this window?", "Close window"),
        (Departure::Browser, "Quit now?", "Quit"),
    ] {
        let (screen, _) = asked(leave(departure));
        assert_eq!(title(&screen), question);
        assert!(screen.exists("What you did on example.com may not be saved."));
        assert_eq!(behind(leave(departure), action), Answer::Accept);
        assert_eq!(behind(leave(departure), "Stay"), Answer::Refuse);
    }
}

#[test]
fn a_new_password_can_be_saved_postponed_or_never_saved() {
    let (screen, _) = asked(save_password("ada", false));
    assert_eq!(title(&screen), "Save this password?");
    let question = role(Role::AlertDialog);
    for word in ["ada", "example.com"] {
        assert!(screen.exists(label(word).within(&question)), "{word}");
    }
    let expected = [
        ("Save", Answer::Accept),
        ("Not now", Answer::Refuse),
        ("Never for this site", Answer::RefuseAlways),
    ];
    for (name, answer) in expected {
        assert_eq!(behind(save_password("ada", false), name), answer, "{name}");
    }
}

#[test]
fn a_password_that_changed_is_updated() {
    let (screen, _) = asked(save_password("", true));
    assert_eq!(title(&screen), "Update this password?");
    assert!(screen.exists("No user name"));
    assert!(!screen.exists(button("Never for this site")));
    assert_eq!(behind(save_password("", true), "Update"), Answer::Accept);
}

#[test]
fn a_password_is_never_shown() {
    let (screen, _) = asked(save_password("ada", false));
    assert!(!screen.dump().contains("open sesame"));
}

#[test]
fn saving_a_password_does_not_take_the_keyboard() {
    let (screen, _) = asked(save_password("ada", false));
    assert!(screen.focused().is_none(), "one may be typing already");
}

#[test]
fn another_application_opens_once_or_always() {
    let (screen, _) = asked(open_application());
    assert!(screen.exists("mailto:ada@example.com"));
    let expected = [
        ("Open", Answer::Accept),
        ("Always for this site", Answer::AcceptAlways),
        ("Not now", Answer::Refuse),
    ];
    for (name, answer) in expected {
        assert_eq!(behind(open_application(), name), answer, "{name}");
    }
}

#[test]
fn another_application_is_wanted_by_whoever_leads_there() {
    let wanted_by = |origin: Option<&str>| PageQuestion::OpenApplication {
        url: "meet:one".into(),
        origin: origin.map(str::to_owned),
    };
    let (screen, _) = asked(wanted_by(Some("https://ads.example")));
    assert!(screen.exists(role(Role::Label).containing("ads.example wants")));
    let (screen, _) = asked(wanted_by(None));
    assert!(screen.exists(role(Role::Label).containing("This page wants")));
    let always = button("Always for this site");
    assert!(!screen.exists(always), "nobody would be allowed");
}

#[test]
fn the_real_ending_of_a_dangerous_file_shows() {
    let name = format!("{}\u{202e}gpj.exe", "photo of the holidays ".repeat(12));
    let (screen, _) = asked(dangerous_file(&name));
    assert_eq!(title(&screen), "Keep this file?");
    assert!(!screen.dump().contains('\u{202e}'));
}

#[test]
fn a_dangerous_file_is_kept_or_discarded() {
    let file = || dangerous_file("setup.exe");
    assert_eq!(behind(file(), "Keep it"), Answer::Accept);
    assert_eq!(behind(file(), "Discard"), Answer::Refuse);
}

#[test]
fn questions_wait_for_their_turn() {
    let (mut browser, tab) = reading();
    ask(&mut browser, tab, permission(vec![PermissionKind::Camera]));
    ask(&mut browser, tab, open_application());
    let mut screen = screen(browser);
    assert_eq!(title(&screen), "meet.example.com would like to");
    screen.click(button("Not now"));
    screen.settle();
    assert_eq!(title(&screen), "Open another application?");
}
