//! Boards as documents.

use super::{Canvas, GARDEN, block, garden};
use solstice_application::effect::{Effect, FileRequest};
use solstice_application::features::boards::{BoardCommand, CanvasCommand};
use solstice_application::internal_page::InternalPage;
use solstice_application::ports::storage::DocumentKey;
use solstice_application::state::{Overlay, Question};
use solstice_application::{Command, Documents};
use solstice_domain::ids::BoardId;
use solstice_domain::theme::brand;
use solstice_testkit::browser::Browser;
use std::collections::BTreeSet;

fn names(browser: &Browser) -> Vec<&str> {
    let boards = browser.state().boards.iter();
    boards.map(|(_, session)| &*session.board().name).collect()
}

#[test]
fn a_new_board_opens_in_its_own_tab_and_is_saved() {
    let mut browser = Browser::new();
    browser.send(BoardCommand::Create);
    let tab = browser.active_tab().unwrap();
    let id = browser.documents().boards[0].id;
    let page = browser.state().internal_page(tab);
    assert_eq!(page, Some(InternalPage::Board(id)));
    let tab = browser.state().workspace.tab(tab).unwrap();
    assert_eq!(tab.display_title(), "NewBoard");
}

#[test]
fn new_boards_can_be_told_apart() {
    let mut browser = Browser::new();
    for _ in 0..3 {
        browser.send(BoardCommand::Create);
    }
    assert_eq!(names(&browser), ["NewBoard", "NewBoard 2", "NewBoard 3"]);
}

#[test]
fn an_open_board_is_shown_where_it_already_is() {
    let mut canvas = Canvas::with(Vec::new());
    let tab = canvas.browser.active_tab();
    canvas.browser.open("https://example.com/");
    canvas.browser.send(BoardCommand::Open(GARDEN));
    assert_eq!(canvas.browser.active_tab(), tab);
}

#[test]
fn a_board_opens_on_its_content() {
    let far = block(1, 9_000.0, -4_000.0, 100.0, 100.0);
    let mut browser = Browser::with_documents(Documents {
        boards: vec![garden(vec![far.clone()])],
        ..Documents::default()
    });
    browser.send(BoardCommand::Open(GARDEN));
    let window = browser.window();
    let view = browser.state().board_rect(window, GARDEN).unwrap();
    let session = browser.state().boards.get(GARDEN).unwrap();
    let on_screen = session.viewport.to_screen(far.frame().center());
    assert!((on_screen.x - view.width / 2.0).abs() < 0.5);
    assert!((on_screen.y - view.height / 2.0).abs() < 0.5);
}

#[test]
fn the_tab_follows_the_name_of_the_board() {
    let mut browser = Canvas::with(Vec::new()).browser;
    let tab = browser.active_tab().unwrap();
    let rename = |browser: &mut Browser, name: &str| {
        browser.send(BoardCommand::Rename {
            board: GARDEN,
            name: name.into(),
        });
        let tab = browser.state().workspace.tab(tab).unwrap();
        tab.display_title().to_owned()
    };
    assert_eq!(rename(&mut browser, "Roses"), "Roses");
    assert_eq!(browser.documents().boards[0].name, "Roses");
    // While the user retypes it.
    assert_eq!(rename(&mut browser, ""), "NewBoard");
}

#[test]
fn a_copy_is_another_board_with_the_same_content() {
    let mut browser = Canvas::with(vec![block(1, 0.0, 0.0, 10.0, 10.0)]).browser;
    browser.send(BoardCommand::Duplicate(GARDEN));
    assert_eq!(names(&browser), ["Garden", "Garden 2"]);
    let (copy, _) = browser.state().boards.iter().last().unwrap();
    assert_ne!(copy, GARDEN);
    browser.send(BoardCommand::On(copy, CanvasCommand::SelectAll));
    browser.send(BoardCommand::On(copy, CanvasCommand::DeleteSelection));
    let sizes = browser.state().boards.iter();
    let sizes: Vec<usize> = sizes.map(|(_, s)| s.board().shapes.len()).collect();
    assert_eq!(sizes, [1, 0]);
    // The copy of a copy counts on.
    browser.send(BoardCommand::Duplicate(copy));
    assert_eq!(names(&browser)[2], "Garden 3");
}

#[test]
fn a_board_is_deleted_once_confirmed_with_its_tab() {
    let mut browser = Canvas::with(vec![block(1, 0.0, 0.0, 10.0, 10.0)]).browser;
    let tab = browser.active_tab().unwrap();
    browser.send(BoardCommand::Delete(GARDEN));
    let Some(Overlay::Confirm(asked)) = &browser.window().overlay else {
        panic!("nothing was asked");
    };
    let name = "Garden".into();
    assert_eq!(asked.question, Question::DeleteBoard { name });

    browser.take_effects();
    browser.send(Command::Confirm(true));
    assert!(browser.state().boards.is_empty());
    assert!(browser.state().workspace.tab(tab).is_none());
    let effects = browser.take_effects();
    assert!(effects.contains(&Effect::DeleteDocument(DocumentKey::Board(GARDEN))));
    assert!(effects.contains(&Effect::File(FileRequest::KeepAssets(BTreeSet::new()))));
}

#[test]
fn an_empty_board_is_deleted_without_a_question() {
    let mut browser = Canvas::with(Vec::new()).browser;
    browser.send(BoardCommand::Delete(GARDEN));
    assert!(browser.state().boards.is_empty());
    assert_eq!(browser.window().overlay, None);
}

#[test]
fn a_board_that_no_longer_exists_does_not_open() {
    let mut browser = Browser::new();
    browser.send(BoardCommand::Open(BoardId(404)));
    assert_eq!(browser.active_tab(), None);
}

#[test]
fn looking_around_does_not_save_the_board() {
    let mut canvas = Canvas::with(vec![block(1, 0.0, 0.0, 10.0, 10.0)]);
    let before = canvas.browser.documents().boards[0].clone();
    canvas.browser.advance(1_000);
    canvas.click((5.0, 5.0));
    canvas.send(CanvasCommand::ShowAll);
    canvas.send(CanvasCommand::Undo);
    let boards = &canvas.browser.documents().boards;
    assert_eq!(boards[0], before);
}

#[test]
fn a_board_made_in_the_dark_does_not_dazzle() {
    let mut browser = Browser::new();
    browser.arrange(|state| state.system.dark = true);
    browser.send(BoardCommand::Create);
    let (_, session) = browser.state().boards.iter().next().unwrap();
    assert_eq!(session.board().background, brand::INK);
    assert_eq!(session.pen.color, brand::FROST);
}
