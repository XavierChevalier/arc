//! The notes of the library.

use super::{NOTE, TRIP};
use crate::library::{card, visit};
use crate::support::{Screen, screen};
use solstice_application::Documents;
use solstice_application::features::notes::NoteCommand;
use solstice_application::internal_page::InternalPage;
use solstice_domain::canvas::Note;
use solstice_domain::ids::NoteId;
use solstice_domain::time::DAY;
use solstice_testkit::browser::{Browser, START};
use solstice_testkit::golden::assert_golden;
use solstice_ui::Role;
use solstice_ui::testing::{button, key, label, role};

const LONG_TITLE: &str = "Ideas for the talk nobody has asked me to give yet";

fn note(id: NoteId, title: &str, body: &str, days: i64) -> Note {
    Note {
        id,
        title: title.into(),
        body: body.into(),
        updated_at: START.plus(-days * DAY),
    }
}

fn shelf() -> Browser {
    library(vec![
        note(NOTE, "Week in the mountains", TRIP, 0),
        note(NoteId(5), LONG_TITLE, "Start with the sea.\n\n- Boats", 1),
        note(NoteId(6), "", "", 400),
    ])
}

fn library(notes: Vec<Note>) -> Browser {
    let mut browser = Browser::with_documents(Documents {
        notes,
        ..Documents::default()
    });
    visit(&mut browser, "solstice://library/notes");
    browser
}

fn shown(screen: &Screen) -> Option<InternalPage> {
    let browser = screen.state();
    let tab = browser.state().active_tab(browser.window())?;
    browser.state().internal_page(tab)
}

#[test]
fn a_note_opens_from_its_card() {
    let mut screen = screen(shelf());
    screen.click(button("Week in the mountains"));
    assert_eq!(shown(&screen), Some(InternalPage::Note(NOTE)));
}

#[test]
fn a_new_note_is_made_from_the_library() {
    let mut screen = screen(library(Vec::new()));
    assert!(screen.exists(label("No notes yet")));
    screen.click(key("create"));
    assert!(matches!(shown(&screen), Some(InternalPage::Note(_))));
}

#[test]
fn a_note_without_a_title_still_has_a_name() {
    let screen = screen(shelf());
    assert!(screen.exists(button("Untitled note")));
}

#[test]
fn a_note_is_copied_from_its_menu() {
    let mut screen = screen(shelf());
    screen.click(button("More about Week in the mountains"));
    screen.click(role(Role::MenuItem).named("Copy the text"));
    let copy = NoteCommand::CopyMarkdown(NOTE);
    assert!(screen.messages().contains(&copy.into()));
}

#[test]
fn notes_side_by_side() {
    assert_golden("screens/notes-library", &card(shelf(), 1.0));
}

#[test]
fn a_library_without_notes() {
    let picture = card(library(Vec::new()), 1.0);
    assert_golden("screens/notes-library-empty", &picture);
}
