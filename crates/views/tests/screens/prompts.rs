//! Questions of pages: who asks, what is at stake, and which answer comes first.

mod certificate;
mod fields;
mod golden;
mod speech;

use crate::stage::situations::{ask, reading};
use crate::support::{Screen, screen};
use solstice_application::Command;
use solstice_application::features::prompts::{Answer, PageQuestion, PromptCommand};
use solstice_application::ports::engine::{RequestId, Secret};
use solstice_domain::ids::{DownloadId, PromptId};
use solstice_domain::permissions::PermissionKind;
use solstice_ui::prelude::{Key, Role};
use solstice_ui::testing::{button, role};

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

fn answers(id: PromptId, answers: impl IntoIterator<Item = Answer>) -> Vec<Command> {
    let commands = answers.into_iter();
    let commands = commands.map(|answer| PromptCommand { prompt: id, answer });
    commands.map(Command::from).collect()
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
    }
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
    let (mut screen, id) = asked(permission(vec![PermissionKind::Camera]));
    for answer in ["Allow this time", "Always allow", "Not now", "Never allow"] {
        screen.click(button(answer));
    }
    let expected = [
        Answer::Accept,
        Answer::AcceptAlways,
        Answer::Refuse,
        Answer::RefuseAlways,
    ];
    assert_eq!(screen.messages(), answers(id, expected));
}

#[test]
fn a_permission_asked_each_time_cannot_be_given_for_good() {
    let (screen, _) = asked(permission(vec![PermissionKind::ScreenCapture]));
    assert!(screen.exists(button("Allow this time")));
    assert!(!screen.exists(button("Always allow")));
}

#[test]
fn the_answer_of_a_hurried_enter_never_hurts() {
    let leave = PageQuestion::LeavePage {
        request: REQUEST,
        closing: false,
    };
    let questions = [
        permission(vec![PermissionKind::Camera]),
        leave,
        open_application(),
        dangerous_file("setup.exe"),
        certificate::expired(),
    ];
    for question in questions {
        let (mut screen, id) = asked(question.clone());
        screen.press_key(Key::Enter);
        let expected = answers(id, [Answer::Refuse]);
        assert_eq!(screen.messages(), expected, "{question:?}");
    }
}

#[test]
fn escape_refuses() {
    for question in [permission(vec![PermissionKind::Camera]), open_application()] {
        let (mut screen, id) = asked(question);
        screen.press_key(Key::Escape);
        assert_eq!(screen.messages(), answers(id, [Answer::Refuse]));
    }
}

#[test]
fn leaving_a_page_says_what_may_be_lost() {
    for (closing, question, action) in [
        (false, "Leave this page?", "Leave"),
        (true, "Close this tab?", "Close tab"),
    ] {
        let request = REQUEST;
        let (mut screen, id) = asked(PageQuestion::LeavePage { request, closing });
        assert_eq!(title(&screen), question);
        assert!(screen.exists("What you did on example.com may not be saved."));
        screen.click(button(action));
        screen.click(button("Stay"));
        let expected = answers(id, [Answer::Accept, Answer::Refuse]);
        assert_eq!(screen.messages(), expected);
    }
}

#[test]
fn a_new_password_can_be_saved_postponed_or_never_saved() {
    let (mut screen, id) = asked(save_password("ada", false));
    assert_eq!(title(&screen), "Save this password?");
    assert!(screen.exists("ada") && screen.exists("example.com"));
    for answer in ["Save", "Not now", "Never for this site"] {
        screen.click(button(answer));
    }
    let expected = [Answer::Accept, Answer::Refuse, Answer::RefuseAlways];
    assert_eq!(screen.messages(), answers(id, expected));
}

#[test]
fn a_password_that_changed_is_updated() {
    let (mut screen, id) = asked(save_password("", true));
    assert_eq!(title(&screen), "Update this password?");
    assert!(screen.exists("No user name"));
    assert!(!screen.exists(button("Never for this site")));
    screen.click(button("Update"));
    assert_eq!(screen.messages(), answers(id, [Answer::Accept]));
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
    let (mut screen, id) = asked(open_application());
    assert!(screen.exists("mailto:ada@example.com"));
    screen.click(button("Open"));
    screen.click(button("Always for this site"));
    screen.click(button("Not now"));
    let expected = [Answer::Accept, Answer::AcceptAlways, Answer::Refuse];
    assert_eq!(screen.messages(), answers(id, expected));
}

#[test]
fn the_real_ending_of_a_dangerous_file_shows() {
    let name = format!("{}\u{202e}gpj.exe", "photo of the holidays ".repeat(12));
    let (mut screen, id) = asked(dangerous_file(&name));
    assert_eq!(title(&screen), "Keep this file?");
    assert!(!screen.dump().contains('\u{202e}'));
    screen.click(button("Keep it"));
    screen.click(button("Discard"));
    let expected = answers(id, [Answer::Accept, Answer::Refuse]);
    assert_eq!(screen.messages(), expected);
}

#[test]
fn questions_wait_for_their_turn() {
    let (mut browser, tab) = reading();
    ask(&mut browser, tab, permission(vec![PermissionKind::Camera]));
    ask(&mut browser, tab, open_application());
    let screen = screen(browser);
    assert_eq!(screen.find_all(role(Role::AlertDialog)).len(), 1);
    assert_eq!(title(&screen), "meet.example.com would like to");
}
