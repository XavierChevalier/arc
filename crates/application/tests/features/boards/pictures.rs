//! Pictures put on a board from files.

use super::{Canvas, GARDEN, garden};
use solstice_application::effect::{FileRequest, SystemRequest};
use solstice_application::event::{StorageEvent, WindowEvent};
use solstice_application::features::boards::{BoardCommand, CanvasCommand, Tool};
use solstice_application::features::toasts::{Message, Problem};
use solstice_application::ports::system::{FileDialogKind, SystemEvent};
use solstice_application::{AskId, Boot, Documents, Event};
use solstice_domain::canvas::{Shape, ShapeKind};
use solstice_domain::geometry::{Point, Rect, Size};
use solstice_domain::theme::brand;
use solstice_testkit::browser::{Browser, START, boot_with};
use std::collections::BTreeSet;
use std::path::PathBuf;

fn picture(id: u64, asset: &str) -> Shape {
    Shape {
        id,
        kind: ShapeKind::Image {
            asset: asset.into(),
            source_url: None,
        },
        bounds: Rect::new(id as f32 * 100.0, 0.0, 50.0, 50.0),
        color: brand::INK,
        stroke_width: 0.0,
    }
}

fn file_requests(browser: &mut Browser) -> Vec<FileRequest> {
    browser.take_file_requests()
}

/// Reads and stores the files asked for, as the disk does.
fn deliver(browser: &mut Browser, size: Size) {
    for request in file_requests(browser) {
        let FileRequest::Read { ask, .. } = request else {
            panic!("{request:?}");
        };
        let bytes = vec![1, 2, 3];
        browser.storage(StorageEvent::FileRead { ask, bytes });
    }
    store(browser, size);
}

/// Stores the pictures given, as the disk does.
fn store(browser: &mut Browser, size: Size) {
    for request in file_requests(browser) {
        let FileRequest::StoreAsset { ask, bytes } = request else {
            panic!("{request:?}");
        };
        assert_eq!(&*bytes, [1, 2, 3]);
        let name = "rose".into();
        browser.storage(StorageEvent::AssetStored { ask, name, size });
    }
}

/// The dialog shown to choose pictures.
fn dialog(canvas: &mut Canvas) -> AskId {
    canvas.browser.take_effects();
    canvas.send(CanvasCommand::InsertImage);
    let requests = canvas.browser.take_system_requests();
    let [SystemRequest::ShowDialog { ask, dialog }] = &requests[..] else {
        panic!("{requests:?}");
    };
    assert_eq!(dialog.kind, FileDialogKind::OpenFiles);
    assert!(dialog.filters[0].extensions.contains(&"png".to_owned()));
    *ask
}

#[test]
fn a_chosen_picture_lands_in_the_middle_of_the_view_and_is_selected() {
    let mut canvas = Canvas::with(Vec::new());
    canvas.tool(Tool::Pen);
    let ask = dialog(&mut canvas);
    let paths = vec![PathBuf::from("/home/ada/rose.png")];
    canvas
        .browser
        .system(SystemEvent::FilesChosen { ask, paths });
    deliver(&mut canvas.browser, Size::new(300.0, 200.0));

    let browser = &canvas.browser;
    let view = browser
        .state()
        .board_rect(browser.window(), GARDEN)
        .unwrap();
    let [shape] = canvas.shapes() else {
        panic!("{:?}", canvas.shapes());
    };
    let expected = Point::new(view.width / 2.0, view.height / 2.0);
    assert!(shape.frame().center().distance(expected) < 0.5);
    assert_eq!((shape.bounds.width, shape.bounds.height), (300.0, 200.0));
    assert_eq!(canvas.selected(), [shape.id]);
    assert_eq!(canvas.session().tool, Tool::Select);
}

#[test]
fn a_large_picture_is_reduced_to_fit_in_the_view() {
    let mut canvas = Canvas::with(Vec::new());
    let ask = dialog(&mut canvas);
    let paths = vec![PathBuf::from("/home/ada/rose.png")];
    canvas
        .browser
        .system(SystemEvent::FilesChosen { ask, paths });
    deliver(&mut canvas.browser, Size::new(6_000.0, 3_000.0));
    let bounds = canvas.shapes()[0].bounds;
    let browser = &canvas.browser;
    let view = browser
        .state()
        .board_rect(browser.window(), GARDEN)
        .unwrap();
    assert!(bounds.width < view.width && bounds.height < view.height);
    assert!((bounds.width / bounds.height - 2.0).abs() < 0.01);
}

#[test]
fn dropped_files_land_under_the_pointer_side_by_side() {
    let mut canvas = Canvas::with(Vec::new());
    canvas.browser.take_effects();
    canvas.send(CanvasCommand::DropFiles {
        paths: vec!["/tmp/a.png".into(), "/tmp/b.png".into()],
        position: Point::new(200.0, 300.0),
    });
    deliver(&mut canvas.browser, Size::new(100.0, 100.0));
    let centers: Vec<Point> = canvas.shapes().iter().map(|s| s.frame().center()).collect();
    assert_eq!(centers[0], Point::new(200.0, 300.0));
    assert!(centers[1].x > centers[0].x && centers[1].y > centers[0].y);
}

#[test]
fn a_picture_longer_than_the_view_leaves_a_margin_around_it() {
    for size in [Size::new(9_000.0, 90.0), Size::new(90.0, 9_000.0)] {
        let mut canvas = Canvas::with(Vec::new());
        let window = canvas.browser.window_id();
        let (small, scale) = (Size::new(900.0, 600.0), 1.0);
        let resized = WindowEvent::Resized { size: small, scale };
        canvas.browser.handle(Event::Window(window, resized));
        canvas.browser.take_effects();
        canvas.send(CanvasCommand::DropFiles {
            paths: vec!["/tmp/ribbon.png".into()],
            position: Point::new(200.0, 300.0),
        });
        deliver(&mut canvas.browser, size);
        let bounds = canvas.shapes()[0].bounds;
        let browser = &canvas.browser;
        let view = browser
            .state()
            .board_rect(browser.window(), GARDEN)
            .unwrap();
        assert!(bounds.width < view.width * 0.95, "{bounds:?}");
        assert!(bounds.height < view.height * 0.95, "{bounds:?}");
    }
}

#[test]
fn a_text_pasted_twice_does_not_hide_under_itself() {
    let mut canvas = Canvas::with(Vec::new());
    for _ in 0..3 {
        canvas.browser.take_effects();
        canvas.send(CanvasCommand::Paste);
        let requests = canvas.browser.take_system_requests();
        let [SystemRequest::PasteImage { ask }] = requests[..] else {
            panic!("{requests:?}");
        };
        let png = None;
        canvas
            .browser
            .storage(StorageEvent::ImagePasted { ask, png });
        let requests = canvas.browser.take_system_requests();
        let [SystemRequest::Paste { ask }] = requests[..] else {
            panic!("{requests:?}");
        };
        let text = Some("Water the roses".into());
        canvas
            .browser
            .storage(StorageEvent::TextPasted { ask, text });
    }
    let places: BTreeSet<(i64, i64)> = canvas
        .shapes()
        .iter()
        .map(|shape| (shape.bounds.x as i64, shape.bounds.y as i64))
        .collect();
    assert_eq!(places.len(), 3);
}

#[test]
fn a_file_that_is_not_a_picture_is_explained() {
    let mut canvas = Canvas::with(Vec::new());
    canvas.browser.take_effects();
    canvas.send(CanvasCommand::DropFiles {
        paths: vec!["/tmp/notes.txt".into()],
        position: Point::new(0.0, 0.0),
    });
    let requests = file_requests(&mut canvas.browser);
    let [FileRequest::Read { ask, .. }] = requests[..] else {
        panic!("{requests:?}");
    };
    canvas.browser.storage(StorageEvent::FileRefused {
        ask,
        reason: "not an image".into(),
    });
    let toast = canvas.browser.window().toasts.last().unwrap();
    assert_eq!(toast.message, Message::Problem(Problem::ImageUnreadable));
    assert!(canvas.shapes().is_empty());
}

fn kept_at_start(boot: Boot) -> Option<BTreeSet<String>> {
    let mut browser = Browser::boot(boot, START);
    let requests = file_requests(&mut browser).into_iter();
    requests.into_iter().find_map(|request| match request {
        FileRequest::KeepAssets(used) => Some(used),
        _ => None,
    })
}

fn with_a_picture() -> Documents {
    Documents {
        boards: vec![garden(vec![picture(1, "rose")])],
        ..Documents::default()
    }
}

#[test]
fn images_without_a_board_are_cleaned_when_the_browser_starts() {
    let kept = kept_at_start(boot_with(with_a_picture()));
    assert_eq!(kept, Some(BTreeSet::from(["rose".into()])));
}

#[test]
fn nothing_is_cleaned_when_a_document_was_damaged() {
    // The board that uses the image may be the one that could not be read.
    let boot = Boot {
        recovered: true,
        ..boot_with(with_a_picture())
    };
    assert_eq!(kept_at_start(boot), None);
}

#[test]
fn deleting_a_board_spares_the_images_others_can_still_bring_back() {
    let mut canvas = Canvas::with(vec![picture(1, "rose"), picture(2, "tulip")]);
    canvas.send(CanvasCommand::SelectAll);
    canvas.send(CanvasCommand::DeleteSelection);
    let browser = &mut canvas.browser;
    browser.send(BoardCommand::Create);
    let (other, _) = browser.state().boards.iter().last().unwrap();
    browser.take_effects();
    browser.send(BoardCommand::Erase(other));
    let kept = FileRequest::KeepAssets(BTreeSet::from(["rose".into(), "tulip".into()]));
    assert_eq!(file_requests(browser), [kept]);
}

fn is_in_the_middle(canvas: &Canvas, bounds: Rect) -> bool {
    let browser = &canvas.browser;
    let seen = browser.state().board_rect(browser.window(), GARDEN);
    let seen = seen.unwrap();
    let middle = Point::new(seen.width / 2.0, seen.height / 2.0);
    bounds.center().distance(middle) < 0.5
}

/// What the clipboard is asked for.
fn pasting(canvas: &mut Canvas) -> AskId {
    canvas.browser.take_effects();
    canvas.send(CanvasCommand::Paste);
    let requests = canvas.browser.take_system_requests();
    let [SystemRequest::PasteImage { ask }] = requests[..] else {
        panic!("{requests:?}");
    };
    ask
}

/// The clipboard has no picture: its text is asked for.
fn pasting_text(canvas: &mut Canvas) -> AskId {
    let ask = pasting(canvas);
    let png = None;
    canvas
        .browser
        .storage(StorageEvent::ImagePasted { ask, png });
    let requests = canvas.browser.take_system_requests();
    let [SystemRequest::Paste { ask }] = requests[..] else {
        panic!("{requests:?}");
    };
    ask
}

#[test]
fn a_copied_picture_is_pasted_in_the_middle_of_the_view() {
    let mut canvas = Canvas::with(Vec::new());
    let ask = pasting(&mut canvas);
    let png = Some(vec![1, 2, 3]);
    canvas
        .browser
        .storage(StorageEvent::ImagePasted { ask, png });
    store(&mut canvas.browser, Size::new(200.0, 100.0));
    let shapes = canvas.shapes();
    assert_eq!(shapes.len(), 1);
    assert!(matches!(&shapes[0].kind, ShapeKind::Image { asset, .. } if asset == "rose"));
    assert!(is_in_the_middle(&canvas, shapes[0].bounds));
}

#[test]
fn a_copied_text_is_pasted_as_one_step() {
    let mut canvas = Canvas::with(Vec::new());
    let ask = pasting_text(&mut canvas);
    let text = Some("Water the plants\n".into());
    canvas
        .browser
        .storage(StorageEvent::TextPasted { ask, text });
    let shapes = canvas.shapes();
    assert!(
        matches!(&shapes[0].kind, ShapeKind::Text { text, .. } if text == "Water the plants"),
        "{shapes:?}"
    );
    assert!(is_in_the_middle(&canvas, shapes[0].bounds));
    assert_eq!(canvas.selected(), [shapes[0].id]);
    canvas.send(CanvasCommand::Undo);
    assert_eq!(canvas.shapes(), []);
}

#[test]
fn a_long_text_is_pasted_as_a_paragraph() {
    let mut canvas = Canvas::with(Vec::new());
    let ask = pasting_text(&mut canvas);
    let text = Some("so many words ".repeat(60));
    canvas
        .browser
        .storage(StorageEvent::TextPasted { ask, text });
    let bounds = canvas.shapes()[0].bounds;
    assert!(bounds.width <= 480.0 && bounds.height > 200.0, "{bounds:?}");
}

#[test]
fn an_empty_clipboard_is_explained() {
    let mut canvas = Canvas::with(Vec::new());
    let ask = pasting_text(&mut canvas);
    let text = None;
    canvas
        .browser
        .storage(StorageEvent::TextPasted { ask, text });
    let toast = canvas.browser.window().toasts.last().unwrap();
    assert_eq!(toast.message, Message::Problem(Problem::ClipboardEmpty));
}
