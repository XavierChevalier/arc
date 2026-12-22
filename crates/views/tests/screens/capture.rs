//! Taking pictures of pages.

#![allow(
    clippy::unwrap_used,
    reason = "a test that goes wrong should stop at once"
)]

mod pictures;

use crate::support::{Screen, screen};
use solstice_application::Documents;
use solstice_application::effect::{Effect, SystemRequest};
use solstice_application::features::capture::{CaptureCommand, CaptureStep};
use solstice_application::ports::engine::{CaptureArea, EngineEvent, EngineRequest};
use solstice_application::ports::system::ClipboardContent;
use solstice_domain::canvas::Board;
use solstice_domain::geometry::{Point, Rect};
use solstice_domain::ids::BoardId;
use solstice_domain::theme::brand;
use solstice_testkit::browser::{Browser, START};
use solstice_ui::testing::{Query, button, label, role};
use solstice_ui::{Key, Modifiers, PointerButton, Role};

const GARDEN: BoardId = BoardId(50);
const PNG: &[u8] = b"\x89PNG picture";
const ADDRESS: &str = "https://example.com/garden";

/// A browser that shows a page, and knows a board.
fn on_a_page() -> Browser {
    let mut browser = Browser::with_documents(Documents {
        boards: vec![Board {
            id: GARDEN,
            name: "Garden".into(),
            background: brand::FROST,
            shapes: Vec::new(),
            updated_at: START,
        }],
        ..Documents::default()
    });
    browser.open(ADDRESS);
    browser
}

fn selecting() -> Browser {
    let mut browser = on_a_page();
    browser.send(CaptureCommand::Start);
    browser
}

/// The picture of the page is there.
fn taken() -> Browser {
    let mut browser = on_a_page();
    browser.send(CaptureCommand::TakeVisible);
    let tab = browser.active_tab().unwrap();
    let png = PNG.into();
    browser.report(EngineEvent::Captured { tab, png });
    browser
}

fn page(screen: &Screen) -> Rect {
    let browser = screen.state();
    browser.state().captured_page(browser.window()).unwrap()
}

fn area(screen: &Screen) -> Option<Rect> {
    match &screen.state().window().capture()?.step {
        CaptureStep::Selecting(selection) => selection.area,
        _ => None,
    }
}

/// Goes from one point of the page to another with the button held.
fn drag(screen: &mut Screen, from: (f32, f32), to: (f32, f32)) {
    let page = page(screen);
    screen.move_pointer(page.x + from.0, page.y + from.1);
    screen.press_button(PointerButton::Primary);
    screen.move_pointer(page.x + to.0, page.y + to.1);
}

fn release(screen: &mut Screen) {
    screen.release_button(PointerButton::Primary);
}

fn capture() -> Query {
    role(Role::Dialog).named("Capture")
}

fn asked_areas(screen: &mut Screen) -> Vec<CaptureArea> {
    let mut areas = Vec::new();
    screen.set(|browser| {
        let effects = browser.take_effects().into_iter();
        let captures = effects.filter_map(|effect| match effect {
            Effect::Engine(EngineRequest::Capture { area, .. }) => Some(area),
            _ => None,
        });
        areas = captures.collect();
    });
    areas
}

#[test]
fn an_area_is_drawn_over_the_page() {
    let mut screen = screen(selecting());
    drag(&mut screen, (100.0, 80.0), (400.0, 280.0));
    release(&mut screen);
    let page = page(&screen);
    let expected = Rect::new(page.x + 100.0, page.y + 80.0, 300.0, 200.0);
    assert_eq!(area(&screen), Some(expected));
    assert!(screen.exists(label("300 × 200").within(capture())));
}

#[test]
fn the_size_is_told_in_pixels_of_the_page() {
    let mut browser = selecting();
    let tab = browser.active_tab().unwrap();
    browser.arrange(|state| {
        state.pages.get_mut(&tab).unwrap().page.zoom = 2.0;
    });
    let mut screen = screen(browser);
    drag(&mut screen, (100.0, 80.0), (400.0, 280.0));
    assert!(screen.exists(label("150 × 100").within(capture())));
}

#[test]
fn the_area_is_taken_once_drawn() {
    let mut screen = screen(selecting());
    drag(&mut screen, (100.0, 80.0), (400.0, 280.0));
    release(&mut screen);
    screen.click(button("This area"));
    let taken = CaptureArea::Region {
        x: 100,
        y: 80,
        width: 300,
        height: 200,
    };
    assert_eq!(asked_areas(&mut screen), [taken]);
}

#[test]
fn an_area_is_moved_and_stretched_with_the_arrows() {
    let mut screen = screen(selecting());
    drag(&mut screen, (100.0, 80.0), (400.0, 280.0));
    release(&mut screen);
    let before = area(&screen).unwrap();
    screen.press_key(Key::ArrowRight);
    screen.press_key((Modifiers::ALT, Key::ArrowDown));
    assert_eq!(
        area(&screen),
        Some(before.translated(Point::new(10.0, 1.0)))
    );
    screen.press_key((Modifiers::SHIFT, Key::ArrowDown));
    let taller = Rect::new(
        before.x + 10.0,
        before.y + 1.0,
        before.width,
        before.height + 10.0,
    );
    assert_eq!(area(&screen), Some(taller));
    screen.press_key(Key::Enter);
    assert_eq!(asked_areas(&mut screen).len(), 1);
}

#[test]
fn the_buttons_do_not_hide_what_is_being_chosen() {
    let mut screen = screen(selecting());
    drag(&mut screen, (100.0, 80.0), (400.0, 280.0));
    screen.settle();
    assert!(!screen.exists(button("Visible part")));
    release(&mut screen);
    assert!(screen.exists(button("Visible part")));
}

#[test]
fn the_visible_part_and_the_whole_page_are_one_press_away() {
    for (name, expected) in [
        ("Visible part", CaptureArea::Viewport),
        ("Whole page", CaptureArea::FullPage),
    ] {
        let mut screen = screen(selecting());
        screen.click(button(name));
        assert_eq!(asked_areas(&mut screen), [expected]);
    }
}

#[test]
fn escape_leaves_the_capture() {
    for browser in [selecting(), taken()] {
        let mut screen = screen(browser);
        screen.press_key(Key::Escape);
        assert_eq!(screen.state().window().overlay, None);
    }
}

#[test]
fn a_page_is_captured_and_copied_with_enter_alone() {
    let mut screen = screen(selecting());
    screen.press_key(Key::Enter);
    // The ring that turns meanwhile never comes to rest.
    screen.advance(400.0);
    let tab = screen.state().active_tab().unwrap();
    let png = PNG.into();
    screen.set(|browser| browser.report(EngineEvent::Captured { tab, png }));
    screen.settle();
    screen.press_key(Key::Enter);
    let copy = SystemRequest::Copy(ClipboardContent::Image(PNG.to_vec()));
    let mut asked = Vec::new();
    screen.set(|browser| asked = browser.take_system_requests());
    assert!(asked.contains(&copy), "{asked:?}");
}

#[test]
fn a_picture_is_saved_under_the_local_date() {
    let mut screen = screen(taken());
    screen.click(button("Save"));
    let save = CaptureCommand::Save {
        utc_offset_minutes: 0,
    };
    assert!(screen.messages().contains(&save.into()));
}

#[test]
fn a_picture_goes_to_a_known_board_or_a_new_one() {
    for (name, board) in [("Garden", Some(GARDEN)), ("New board", None)] {
        let mut screen = screen(taken());
        screen.click(button("Add to a board"));
        screen.click(role(Role::MenuItem).named(name));
        let add = CaptureCommand::AddToBoard(board);
        assert!(screen.messages().contains(&add.into()));
    }
}
