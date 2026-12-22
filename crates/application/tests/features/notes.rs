//! Writing notes: their title, their tasks, the tabs that show them.

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    reason = "a test that goes wrong should stop at once"
)]

use solstice_application::effect::{Effect, SystemRequest};
use solstice_application::features::notes::{NoteCommand, link_address};
use solstice_application::features::toasts::Message;
use solstice_application::internal_page::InternalPage;
use solstice_application::ports::storage::DocumentKey;
use solstice_application::ports::system::ClipboardContent;
use solstice_application::state::{Overlay, Question};
use solstice_application::{Command, Documents};
use solstice_domain::canvas::Note;
use solstice_domain::ids::{NoteId, TabId};
use solstice_domain::time::Timestamp;
use solstice_testkit::browser::Browser;

const TRIP: NoteId = NoteId(70);

fn note(title: &str, body: &str) -> Note {
    Note {
        id: TRIP,
        title: title.into(),
        body: body.into(),
        updated_at: Timestamp(1),
    }
}

/// A browser with one note, open in a tab.
fn reading(note: Note) -> Browser {
    let mut browser = Browser::with_documents(Documents {
        notes: vec![note],
        ..Documents::default()
    });
    browser.send(NoteCommand::Open(TRIP));
    browser
}

fn write(browser: &mut Browser, body: &str) {
    browser.send(NoteCommand::SetBody {
        note: TRIP,
        body: body.into(),
    });
}

fn name(browser: &mut Browser, title: &str) {
    browser.send(NoteCommand::SetTitle {
        note: TRIP,
        title: title.into(),
    });
}

fn shown_note(browser: &Browser) -> &Note {
    browser.state().notes.get(TRIP).unwrap()
}

fn tab_title(browser: &Browser, tab: TabId) -> &str {
    browser.state().workspace.tab(tab).unwrap().display_title()
}

fn active_title(browser: &Browser) -> &str {
    tab_title(browser, browser.active_tab().unwrap())
}

#[test]
fn a_new_note_opens_in_its_own_tab_and_is_saved() {
    let mut browser = Browser::new();
    browser.send(NoteCommand::Create);
    let tab = browser.active_tab().unwrap();
    let Some(InternalPage::Note(id)) = browser.state().internal_page(tab) else {
        panic!("the tab shows {:?}", browser.state().address(tab));
    };
    assert_eq!(browser.documents().notes[0].id, id);
    assert_eq!(tab_title(&browser, tab), "NewNote");
}

#[test]
fn an_open_note_is_shown_where_it_already_is() {
    let mut browser = reading(note("Trip", "Lisbon"));
    let tab = browser.active_tab();
    browser.open("https://example.com/");
    browser.send(NoteCommand::Open(TRIP));
    assert_eq!(browser.active_tab(), tab);
}

#[test]
fn a_note_that_no_longer_exists_does_not_open() {
    let mut browser = Browser::new();
    browser.send(NoteCommand::Open(NoteId(404)));
    assert_eq!(browser.active_tab(), None);
}

#[test]
fn the_title_follows_the_first_line() {
    let mut browser = reading(note("", ""));
    write(&mut browser, "# Trip to Lisbon\n\nPack light.");
    assert_eq!(shown_note(&browser).title, "Trip to Lisbon");
    write(&mut browser, "# Trip to Porto\n\nPack light.");
    assert_eq!(shown_note(&browser).title, "Trip to Porto");
    assert_eq!(active_title(&browser), "Trip to Porto");
}

#[test]
fn a_title_typed_by_the_user_stays() {
    let mut browser = reading(note("", "First line"));
    name(&mut browser, "Holidays");
    write(&mut browser, "Another first line");
    assert_eq!(shown_note(&browser).title, "Holidays");
    assert_eq!(active_title(&browser), "Holidays");
}

#[test]
fn a_title_that_was_cleared_follows_the_text_again() {
    let mut browser = reading(note("Holidays", "First line"));
    name(&mut browser, "");
    // Empty while it is typed in; the tab still needs a name.
    assert_eq!(shown_note(&browser).title, "");
    assert_eq!(active_title(&browser), "First line");
    write(&mut browser, "Another first line");
    assert_eq!(shown_note(&browser).title, "Another first line");
}

#[test]
fn a_title_that_already_followed_the_text_still_does_after_a_restart() {
    let mut browser = reading(note("", ""));
    write(&mut browser, "Groceries");
    let mut browser = browser.relaunch();
    write(&mut browser, "Groceries for Sunday");
    assert_eq!(shown_note(&browser).title, "Groceries for Sunday");
}

#[test]
fn writing_dates_and_saves_the_note() {
    let mut browser = reading(note("Trip", "Lisbon"));
    browser.advance(5_000);
    write(&mut browser, "Porto");
    let saved = &browser.documents().notes[0];
    assert_eq!(saved.body, "Porto");
    assert_eq!(saved.updated_at, browser.now());
}

#[test]
fn a_task_is_ticked_then_unticked_in_the_text() {
    let mut browser = reading(note("Trip", "Pack:\n\n- [ ] passport\n- [ ] map"));
    browser.send(NoteCommand::ToggleTask {
        note: TRIP,
        line: 2,
    });
    assert_eq!(
        shown_note(&browser).body,
        "Pack:\n\n- [x] passport\n- [ ] map"
    );
    browser.send(NoteCommand::ToggleTask {
        note: TRIP,
        line: 2,
    });
    assert_eq!(
        browser.documents().notes[0].body,
        "Pack:\n\n- [ ] passport\n- [ ] map"
    );
}

#[test]
fn a_note_is_read_formatted_then_edited_again() {
    let mut browser = reading(note("Trip", "**Lisbon**"));
    browser.send(NoteCommand::ToggleReading(TRIP));
    assert!(browser.state().reading.contains(&TRIP));
    browser.send(NoteCommand::ToggleReading(TRIP));
    assert!(!browser.state().reading.contains(&TRIP));
}

#[test]
fn the_text_is_copied_with_its_marks() {
    let mut browser = reading(note("Trip", "**Lisbon**"));
    browser.take_effects();
    browser.send(NoteCommand::CopyMarkdown(TRIP));
    let copied = ClipboardContent::Text("**Lisbon**".into());
    assert_eq!(
        browser.take_system_requests(),
        [SystemRequest::Copy(copied)]
    );
    assert_eq!(browser.window().toasts[0].message, Message::TextCopied);
}

#[test]
fn a_note_is_deleted_once_confirmed() {
    let mut browser = reading(note("Trip", "Lisbon"));
    let tab = browser.active_tab().unwrap();
    browser.send(NoteCommand::Delete(TRIP));
    let Some(Overlay::Confirm(asked)) = &browser.window().overlay else {
        panic!("nothing was asked");
    };
    let expected = Question::DeleteNote {
        title: "Trip".into(),
    };
    assert_eq!(asked.question, expected);
    assert!(browser.state().notes.get(TRIP).is_some());

    browser.take_effects();
    browser.send(Command::Confirm(true));
    assert!(browser.state().notes.is_empty());
    assert!(browser.state().workspace.tab(tab).is_none());
    let deletion = Effect::DeleteDocument(DocumentKey::Note(TRIP));
    assert!(browser.take_effects().contains(&deletion));
}

#[test]
fn a_note_is_kept_when_the_user_changes_their_mind() {
    let mut browser = reading(note("Trip", "Lisbon"));
    browser.send(NoteCommand::Delete(TRIP));
    browser.send(Command::Confirm(false));
    assert!(browser.state().notes.get(TRIP).is_some());
}

#[test]
fn a_blank_note_is_deleted_without_a_question() {
    let mut browser = reading(note("", "  \n"));
    browser.send(NoteCommand::Delete(TRIP));
    assert!(browser.state().notes.is_empty());
    assert_eq!(browser.window().overlay, None);
}

#[test]
fn a_link_may_leave_out_what_a_browser_guesses() {
    assert_eq!(
        link_address("weather.example.com/today").as_deref(),
        Some("https://weather.example.com/today")
    );
    assert_eq!(
        link_address("mailto:ada@example.com").as_deref(),
        Some("mailto:ada@example.com")
    );
}

#[test]
fn a_link_that_runs_code_or_reads_a_file_leads_nowhere() {
    for target in [
        "javascript:alert(1)",
        "data:text/html,<script>alert(1)</script>",
        "file:///etc/passwd",
        "/etc/passwd",
        "see below",
        "",
    ] {
        assert_eq!(link_address(target), None, "{target}");
    }
}
