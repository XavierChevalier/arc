//! What becomes of a picture once it is taken.

use super::{PNG, files, last_message, step, taken};
use solstice_application::effect::{FileRequest, SystemRequest};
use solstice_application::event::StorageEvent;
use solstice_application::features::boards::BoardCommand;
use solstice_application::features::capture::{CaptureCommand, CaptureStep};
use solstice_application::features::toasts::{Message, Offer, Problem, ToastCommand};
use solstice_application::ports::engine::EngineEvent;
use solstice_application::ports::system::ClipboardContent;
use solstice_application::{AskId, Documents};
use solstice_domain::canvas::{Board, ShapeKind};
use solstice_domain::geometry::Size;
use solstice_domain::ids::BoardId;
use solstice_domain::theme::brand;
use solstice_domain::time::Timestamp;
use solstice_testkit::browser::Browser;
use std::path::PathBuf;

#[test]
fn a_picture_is_copied() {
    let mut browser = taken();
    browser.send(CaptureCommand::Copy);
    let copied = SystemRequest::Copy(ClipboardContent::Image(PNG.into()));
    assert_eq!(browser.take_system_requests(), [copied]);
    assert_eq!(browser.window().overlay, None);
    assert_eq!(last_message(&browser), Some(&Message::PictureCopied));
}

fn save(browser: &mut Browser, utc_offset_minutes: i32) -> (AskId, String) {
    browser.send(CaptureCommand::Save { utc_offset_minutes });
    match &files(browser)[..] {
        [
            FileRequest::WritePicture {
                ask,
                file_name,
                png,
            },
        ] => {
            assert_eq!(&**png, PNG);
            (*ask, file_name.clone())
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_saved_picture_is_named_after_the_local_date_and_time() {
    // 2025-10-09, 08:53:20 in universal time.
    let (_, name) = save(&mut taken(), 0);
    assert_eq!(name, "CaptureFileName 2025-10-09 08.53.20.png");
    let (_, name) = save(&mut taken(), 16 * 60);
    assert_eq!(name, "CaptureFileName 2025-10-10 00.53.20.png");
}

#[test]
fn a_saved_picture_can_be_shown_in_its_folder() {
    let mut browser = taken();
    let (ask, _) = save(&mut browser, 0);
    let path = PathBuf::from("/home/ada/Pictures/capture.png");
    browser.storage(StorageEvent::FileWritten {
        ask,
        path: path.clone(),
    });
    assert_eq!(browser.window().overlay, None);
    let toast = browser.window().toasts.last().unwrap().clone();
    assert_eq!(toast.message, Message::PictureSaved { path: path.clone() });
    assert_eq!(toast.offer.map(|(offer, _)| offer), Some(Offer::Show));

    browser.take_effects();
    browser.send(ToastCommand::Act(toast.id));
    let requests = browser.take_system_requests();
    assert_eq!(requests, [SystemRequest::RevealFile(path)]);
}

#[test]
fn a_picture_that_could_not_be_saved_is_not_lost() {
    let mut browser = taken();
    let (ask, _) = save(&mut browser, 0);
    browser.storage(StorageEvent::FileRefused {
        ask,
        reason: "disk full".into(),
    });
    assert!(matches!(step(&browser), Some(CaptureStep::Done(_))));
    let problem = Message::Problem(Problem::System("disk full".into()));
    assert_eq!(last_message(&browser), Some(&problem));
}

/// Answers the request to keep an image, as the disk does.
fn store_asset(browser: &mut Browser) {
    match &files(browser)[..] {
        [FileRequest::StoreAsset { ask, bytes }] => {
            assert_eq!(&**bytes, PNG);
            browser.storage(StorageEvent::AssetStored {
                ask: *ask,
                name: "sunset".into(),
                size: Size::new(640.0, 480.0),
            });
        }
        other => panic!("{other:?}"),
    }
}

fn pictures_of(board: &Board) -> Vec<(&str, Option<&str>)> {
    let kinds = board.shapes.iter().map(|shape| &shape.kind);
    kinds
        .filter_map(|kind| match kind {
            ShapeKind::Image { asset, source_url } => Some((&**asset, source_url.as_deref())),
            _ => None,
        })
        .collect()
}

#[test]
fn a_picture_makes_a_new_board_with_its_source() {
    let mut browser = taken();
    let page = browser.active_tab();
    browser.send(CaptureCommand::AddToBoard(None));
    store_asset(&mut browser);
    let board = &browser.documents().boards[0];
    assert_eq!(browser.window().overlay, None);
    let source = Some("https://example.com/garden");
    assert_eq!(pictures_of(board), [("sunset", source)]);
    // The user stays on the page, and is offered to go to the board.
    assert_eq!(browser.active_tab(), page);
    let board = board.id;
    let toast = browser.window().toasts.last().unwrap();
    let name = "NewBoard".to_owned();
    assert_eq!(toast.message, Message::PictureAdded { board: name });
    let offered = Some((Offer::Show, BoardCommand::Open(board).into()));
    assert_eq!(toast.offer, offered);
}

#[test]
fn a_picture_joins_an_existing_board_beside_what_is_there() {
    let garden = Board {
        id: BoardId(50),
        name: "Garden".into(),
        background: brand::FROST,
        shapes: Vec::new(),
        updated_at: Timestamp(0),
    };
    let mut browser = Browser::with_documents(Documents {
        boards: vec![garden],
        ..Documents::default()
    });
    let tab = browser.open("https://example.com/");
    for _ in 0..2 {
        browser.send(CaptureCommand::TakeVisible);
        browser.report(EngineEvent::Captured {
            tab,
            png: PNG.into(),
        });
        browser.take_effects();
        browser.send(CaptureCommand::AddToBoard(Some(BoardId(50))));
        store_asset(&mut browser);
    }
    let board = browser.state().boards.get(BoardId(50)).unwrap().board();
    let [first, second] = &board.shapes[..] else {
        panic!("{:?}", board.shapes);
    };
    assert!(!first.frame().intersects(&second.frame()));
}

#[test]
fn the_picture_of_another_page_is_not_taken_for_the_one_asked() {
    let mut browser = Browser::new();
    let other = browser.open("https://example.org/");
    browser.open("https://example.com/garden");
    browser.send(CaptureCommand::Start);
    browser.send(CaptureCommand::TakeVisible);
    let waiting = step(&browser).cloned();
    browser.report(EngineEvent::Captured {
        tab: other,
        png: PNG.into(),
    });
    assert_eq!(step(&browser), waiting.as_ref());
}
