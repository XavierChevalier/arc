//! Writing a note, and reading it once laid out.

#![allow(
    clippy::unwrap_used,
    reason = "a test that goes wrong should stop at once"
)]

mod shelf;

use crate::library::{at_night, card, in_french};
use crate::support::{Screen, screen};
use solstice_application::features::notes::NoteCommand;
use solstice_application::features::tabs::TabCommand;
use solstice_application::state::{Overlay, Question};
use solstice_application::{Command, Documents};
use solstice_domain::canvas::Note;
use solstice_domain::ids::NoteId;
use solstice_domain::page::Disposition;
use solstice_testkit::browser::{Browser, START};
use solstice_testkit::golden::assert_golden;
use solstice_ui::testing::{Query, button, label, role};
use solstice_ui::{Key, Modifiers, Role};

const NOTE: NoteId = NoteId(4);
const TRIP: &str = "\
# Week in the mountains

Leave on **Friday evening**, back on *Sunday*. The hut is described \
[on its site](https://hut.example.com/stay), and the [weather](weather.example.com), of course.

## To take

- [x] Boots
- [ ] Sleeping bag, the *warm* one, because nights are cold up there even in August and nobody \
wants to wake up at four in the morning
- [ ] Map
  - [ ] Compass

1. Train at 18:04
2. Bus 12

> The mountains are calling.

Greet them with `println!`:

```
fn main() {
    println!(\"hello\");
}
```
";

/// A browser that shows a note.
fn note(title: &str, body: &str) -> Browser {
    let mut browser = Browser::with_documents(Documents {
        notes: vec![Note {
            id: NOTE,
            title: title.into(),
            body: body.into(),
            updated_at: START,
        }],
        ..Documents::default()
    });
    browser.send(NoteCommand::Open(NOTE));
    browser
}

fn reading(title: &str, body: &str) -> Browser {
    let mut browser = note(title, body);
    browser.send(NoteCommand::ToggleReading(NOTE));
    browser
}

fn field(name: &str) -> Query {
    let kind = if name == "Title" {
        Role::TextInput
    } else {
        Role::MultilineTextInput
    };
    role(kind).named(name)
}

fn written(screen: &Screen) -> Note {
    screen.state().state().notes.get(NOTE).unwrap().clone()
}

fn sent(screen: &Screen, expected: impl Into<Command>) -> bool {
    screen.messages().contains(&expected.into())
}

#[test]
fn a_new_note_is_ready_to_be_written() {
    let mut browser = Browser::new();
    browser.send(NoteCommand::Create);
    let mut screen = screen(browser);
    screen.type_text("Buy bread");
    let notes = &screen.state().state().notes;
    let bodies: Vec<_> = notes.iter().map(|(_, note)| note.body.clone()).collect();
    assert_eq!(bodies, ["Buy bread"]);
}

#[test]
fn the_title_can_be_changed_above_the_text() {
    let mut screen = screen(note("Trip", "Leave on Friday"));
    screen.click(field("Title"));
    screen.press_key(Key::End);
    screen.type_text(" to the sea");
    assert_eq!(written(&screen).title, "Trip to the sea");
    assert_eq!(written(&screen).body, "Leave on Friday");
}

#[test]
fn the_number_of_words_is_told() {
    let screen = screen(note("Trip", "Leave on **Friday**"));
    assert!(screen.exists(label("Edited today at 8:53 · 3 words")));
}

#[test]
fn a_long_text_follows_the_caret() {
    let lines = "one more line\n".repeat(80);
    let mut screen = screen(note("Trip", &lines));
    let before = screen.bounds(field("Text of the note"));
    screen.click(field("Text of the note"));
    screen.press_key((Modifiers::CONTROL, Key::End));
    screen.type_text("the end");
    screen.settle();
    let after = screen.bounds(field("Text of the note"));
    assert!(after.y < before.y, "the end of the text is out of sight");
}

#[test]
fn a_note_can_be_read_without_its_marks() {
    let mut screen = screen(note("Trip", "Leave on **Friday**"));
    screen.click(role(Role::RadioButton).named("Read"));
    assert!(sent(&screen, NoteCommand::ToggleReading(NOTE)));
    assert!(!screen.exists(field("Text of the note")));
    assert!(screen.exists(label("Friday")));
    screen.click(role(Role::RadioButton).named("Write"));
    assert!(screen.exists(field("Text of the note")));
}

#[test]
fn choosing_the_form_on_screen_changes_nothing() {
    let mut screen = screen(reading("Trip", "Leave on **Friday**"));
    screen.click(role(Role::RadioButton).named("Read"));
    assert!(screen.state().state().reading.contains(&NOTE));
}

#[test]
fn tasks_are_ticked_where_they_are_read() {
    let mut screen = screen(reading("Trip", "- [ ] Boots\n- [x] Map"));
    screen.click(role(Role::CheckBox).named("Boots"));
    assert_eq!(written(&screen).body, "- [x] Boots\n- [x] Map");
    screen.click(role(Role::CheckBox).named("Map"));
    assert_eq!(written(&screen).body, "- [x] Boots\n- [ ] Map");
}

#[test]
fn a_link_opens_in_a_tab() {
    let mut screen = screen(reading("Trip", "See [the hut](hut.example.com)."));
    screen.click(role(Role::Link).named("the hut"));
    let open = TabCommand::Open {
        url: "https://hut.example.com/".into(),
        disposition: Disposition::NewTab,
    };
    assert!(sent(&screen, open), "{:?}", screen.messages());
}

#[test]
fn a_link_that_runs_code_is_only_text() {
    let screen = screen(reading("Trip", "Do not [click](javascript:alert(1)) here"));
    assert!(screen.exists(label("click")));
    assert!(!screen.exists(role(Role::Link).named("click")));
}

#[test]
fn a_heading_that_is_the_title_is_not_read_twice() {
    let screen = screen(reading("Trip", "# Trip\n\n## Before\n\nPack"));
    assert!(screen.exists(role(Role::Heading).named("Before")));
    assert!(!screen.exists(role(Role::Heading).named("Trip")));
}

#[test]
fn the_text_can_be_copied() {
    let mut screen = screen(note("Trip", "Leave on **Friday**"));
    screen.click(button("Copy the text"));
    assert!(sent(&screen, NoteCommand::CopyMarkdown(NOTE)));
}

#[test]
fn deleting_a_note_asks_first() {
    let mut screen = screen(note("Trip", "Leave on Friday"));
    screen.click(button("Delete the note"));
    assert!(matches!(
        &screen.state().window().overlay,
        Some(Overlay::Confirm(confirmation))
            if confirmation.question == Question::DeleteNote { title: "Trip".into() }
    ));
}

#[test]
fn a_note_being_written() {
    assert_golden(
        "screens/notes-write",
        &card(note("Week in the mountains", TRIP), 1.0),
    );
}

#[test]
fn a_note_being_read() {
    let browser = reading("Week in the mountains", TRIP);
    assert_golden("screens/notes-read", &card(browser, 1.0));
}

#[test]
fn a_note_being_read_at_night_in_french() {
    let mut browser = reading("Week in the mountains", TRIP);
    in_french(&mut browser);
    at_night(&mut browser);
    assert_golden("screens/notes-read-night", &card(browser, 1.0));
}

#[test]
fn a_blank_note() {
    let mut browser = note("", "");
    in_french(&mut browser);
    assert_golden("screens/notes-blank", &card(browser, 1.0));
}
