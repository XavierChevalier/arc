//! "Are you sure?"

use crate::stage::situations::{in_french, overlay};
use crate::support::{Screen, screen};
use solstice_application::Command;
use solstice_application::state::{Confirmation, Overlay, Question};
use solstice_testkit::browser::Browser;
use solstice_ui::prelude::{Key, Role};
use solstice_ui::testing::{button, role};

/// Saying yes does nothing here: what follows is the business of each feature.
pub(super) fn about(question: Question) -> Overlay {
    Overlay::Confirm(Box::new(Confirmation {
        question,
        command: Command::Confirm(false),
    }))
}

fn asking(question: Question, french: bool) -> Screen {
    let mut browser = Browser::new();
    if french {
        browser.arrange(in_french);
    }
    overlay(&mut browser, about(question));
    let mut screen = screen(browser);
    screen.settle();
    screen
}

fn delete_space(tabs: usize) -> Question {
    let name = "Garden".into();
    Question::DeleteSpace { name, tabs }
}

fn every_question() -> Vec<Question> {
    vec![
        delete_space(0),
        delete_space(1),
        delete_space(12),
        Question::DeleteFolder {
            name: "Recipes".into(),
            tabs: 3,
        },
        Question::DeleteProfile {
            name: "Work".into(),
        },
        Question::ClearArchive,
        Question::ClearData,
        Question::DeleteBoard {
            name: "Kitchen".into(),
        },
        Question::DeleteNote {
            title: "Shopping".into(),
        },
        Question::OpenDangerousFile {
            file_name: "setup.exe".into(),
        },
        Question::ResetPasswords,
        Question::QuitDuringDownloads { count: 1 },
        Question::QuitDuringDownloads { count: 3 },
    ]
}

fn title(screen: &Screen) -> String {
    screen.find(role(Role::Dialog)).name
}

#[test]
fn it_names_what_would_be_lost() {
    let screen = asking(delete_space(12), false);
    assert_eq!(title(&screen), "Delete the space Garden?");
    assert!(screen.exists("Its 12 tabs go to the archive."));
    assert!(screen.exists(button("Delete space")));
}

#[test]
fn a_hurried_enter_keeps_everything() {
    for question in every_question() {
        let told = format!("{question:?}");
        let mut screen = asking(question, false);
        screen.press_key(Key::Enter);
        assert_eq!(screen.messages(), [Command::Confirm(false)], "{told}");
    }
}

#[test]
fn escape_and_cancel_keep_everything() {
    let ways: [fn(&mut Screen); 2] = [
        |screen| {
            screen.press_key(Key::Escape);
        },
        |screen| screen.click(button("Cancel")),
    ];
    for leave in ways {
        let mut screen = asking(Question::ClearData, false);
        leave(&mut screen);
        assert_eq!(screen.messages(), [Command::Confirm(false)]);
        screen.settle();
        assert!(!screen.exists(role(Role::Dialog)));
    }
}

#[test]
fn agreeing_takes_the_button_that_names_the_action() {
    let mut screen = asking(Question::ClearArchive, false);
    screen.click(button("Empty archive"));
    assert_eq!(screen.messages(), [Command::Confirm(true)]);
}

#[test]
fn the_keyboard_stays_in_the_question() {
    let mut screen = asking(Question::ResetPasswords, false);
    let dialog = role(Role::Dialog);
    for _ in 0..5 {
        screen.press_key(Key::Tab);
        let focused = screen.focused().unwrap().name;
        assert!(screen.exists(button(&focused).within(&dialog)), "{focused}");
    }
}

#[test]
fn every_question_is_asked_in_both_languages() {
    for question in every_question() {
        let [english, french] = [false, true].map(|french| {
            let screen = asking(question.clone(), french);
            let title = title(&screen);
            assert!(title.ends_with('?'), "{title}");
            title
        });
        assert_ne!(english, french);
        assert!(french.ends_with("\u{a0}?"), "{french:?}");
    }
}

#[test]
fn a_file_cannot_hide_its_real_ending() {
    let file_name = "invoice\u{202e}fdp.exe".to_owned();
    let screen = asking(Question::OpenDangerousFile { file_name }, false);
    assert_eq!(title(&screen), "Open invoicefdp.exe?");
}
