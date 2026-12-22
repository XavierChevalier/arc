//! The address of a live folder.

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    reason = "a helper that fails fails its test"
)]

use crate::sidebar::furnished::{Home, known};
use crate::sidebar::scenes::{in_french, lived_in};
use crate::sidebar::studio::{around, assert_part};
use crate::support::{Screen, screen};
use solstice_application::features::folders::{FeedEditor, FeedProblem, FolderCommand};
use solstice_application::state::Overlay;
use solstice_domain::ids::FolderId;
use solstice_testkit::browser::Browser;
use solstice_ui::prelude::{Key, Role};
use solstice_ui::testing::{Query, button, label, role};

const JOURNAL: &str = "https://journal.example.edu";

fn asking(mut browser: Browser, folder: Option<FolderId>) -> Browser {
    browser.send(FolderCommand::EditFeed(folder));
    browser
}

/// The editor of a new live folder, in the middle of something.
fn at_work(browser: Browser, change: impl FnOnce(&mut FeedEditor)) -> Browser {
    let mut browser = asking(browser, None);
    let window = browser.window_id();
    browser.arrange(|state| {
        let overlay = &mut state.windows.get_mut(&window).unwrap().overlay;
        let Some(Overlay::FeedEditor(editor)) = overlay else {
            panic!("the editor is closed");
        };
        change(editor);
    });
    browser
}

fn editor() -> Query {
    role(Role::Dialog).containing("live folder")
}

fn address() -> Query {
    role(Role::TextInput).named("Address of the site or of its feed")
}

fn several_feeds(editor: &mut FeedEditor) {
    JOURNAL.clone_into(&mut editor.url);
    editor.found = vec![
        ("Articles".to_owned(), format!("{JOURNAL}/articles.atom")),
        (String::new(), format!("{JOURNAL}/rss")),
    ];
}

#[test]
fn an_address_is_typed_then_followed_with_enter() {
    let mut screen = screen(asking(Browser::new(), None));
    assert!(screen.is_focused(address()));
    assert!(screen.find(button("Follow").within(editor())).disabled);
    screen.type_text(JOURNAL);
    screen.take_messages();
    screen.press_key(Key::Enter);
    let url = JOURNAL.to_owned();
    assert_eq!(screen.messages(), [FolderCommand::SaveFeed { url }.into()]);
}

#[test]
fn while_the_address_is_read_the_editor_says_so_and_waits() {
    let browser = at_work(Browser::new(), |editor| {
        JOURNAL.clone_into(&mut editor.url);
        editor.checking = true;
    });
    let screen = screen(browser);
    assert!(screen.exists(role(Role::ProgressIndicator).within(editor())));
    assert!(screen.find(button("Follow").within(editor())).disabled);
}

#[test]
fn each_problem_is_explained_next_to_the_address() {
    let problems = [
        (FeedProblem::NotAnAddress, "address"),
        (FeedProblem::Unreachable, "answer"),
        (FeedProblem::NotAFeed, "feed"),
    ];
    for (problem, words) in problems {
        let browser = at_work(Browser::new(), |editor| {
            editor.url = "somewhere".to_owned();
            editor.problem = Some(problem);
        });
        let screen = screen(browser);
        let said = role(Role::Label).containing(words).within(editor());
        assert!(screen.exists(said), "{problem:?} {}", screen.dump());
        assert!(!screen.find(button("Follow").within(editor())).disabled);
    }
}

#[test]
fn a_site_with_several_feeds_lets_one_be_chosen() {
    let mut screen = screen(at_work(Browser::new(), several_feeds));
    // Without a title, a feed goes by its address.
    assert!(screen.exists(button("journal.example.edu/rss")));
    screen.click(button("Articles").within(editor()));
    let url = format!("{JOURNAL}/articles.atom");
    assert_eq!(screen.messages(), [FolderCommand::SaveFeed { url }.into()]);
}

#[test]
fn escape_and_cancel_leave_everything_as_it_was() {
    let mut screen = screen(asking(Browser::new(), None));
    screen.press_key(Key::Escape);
    assert!(!screen.exists(editor()));
    screen.set(|browser| browser.send(FolderCommand::EditFeed(None)));
    screen.click(button("Cancel").within(editor()));
    assert!(screen.state().window().overlay.is_none());
}

#[test]
fn an_ordinary_folder_that_will_follow_a_site_is_named() {
    let known = known();
    let screen = screen(asking(known.browser, Some(known.flats)));
    assert!(screen.exists(role(Role::Dialog).named("A feed for Flats")));
}

#[test]
fn a_live_folder_shows_the_address_it_follows() {
    let mut home = Home::new();
    let folder = home.folder("Bread");
    let feed = solstice_domain::workspace::FeedSource {
        url: JOURNAL.to_owned(),
        refresh_minutes: 60,
    };
    home.workspace.set_feed(folder, Some(feed)).unwrap();
    let screen = screen(asking(home.browser(), Some(folder)));
    assert_eq!(screen.find(address()).value.as_deref(), Some(JOURNAL));
}

fn assert_looks(name: &str, browser: Browser) {
    let nothing = |_: &mut Screen| {};
    let dialog = around(role(Role::Dialog));
    assert_part(&format!("feed-editor-{name}"), browser, nothing, dialog);
}

#[test]
fn a_new_live_folder() {
    assert_looks("new", asking(lived_in("first-light"), None));
}

#[test]
fn feeds_to_choose_from_in_the_dark() {
    let browser = at_work(in_french(lived_in("moonless")), |editor| {
        several_feeds(editor);
        let long = "Une collection au titre si long qu’il ne tiendra jamais sur une seule ligne";
        editor.found.push((
            long.to_owned(),
            format!("{JOURNAL}/collections/anciennes/2025.xml"),
        ));
    });
    assert_looks("choice", browser);
}

#[test]
fn an_address_without_a_feed() {
    let browser = at_work(in_french(lived_in("low-sun")), |editor| {
        editor.url = "example.com".to_owned();
        editor.problem = Some(FeedProblem::NotAFeed);
    });
    assert_looks("problem", browser);
}

#[test]
fn an_address_being_read() {
    let browser = at_work(lived_in("slow-dusk"), |editor| {
        editor.url = "example.com/blog".to_owned();
        editor.checking = true;
    });
    assert_looks("reading", browser);
}

#[test]
fn the_label_above_the_field_is_not_read_twice() {
    let screen = screen(asking(Browser::new(), None));
    let words = "Address of the site or of its feed";
    assert!(!screen.exists(label(words).within(editor())));
}
