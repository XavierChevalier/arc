//! Pictures of pages: choosing what to take, then where it goes.

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    reason = "a test that goes wrong should stop at once"
)]

mod keeping;

use solstice_application::effect::{Effect, FileRequest};
use solstice_application::features::boards::PointerPhase;
use solstice_application::features::capture::{
    CaptureCommand, CapturePointer, CaptureStep, Picture,
};
use solstice_application::features::preview::PreviewCommand;
use solstice_application::features::toasts::{Message, Problem};
use solstice_application::ports::engine::{CaptureArea, EngineEvent, EngineRequest};
use solstice_domain::geometry::{Point, Rect};
use solstice_domain::ids::TabId;
use solstice_testkit::browser::Browser;

const PNG: &[u8] = b"\x89PNG picture";

fn on_a_page() -> (Browser, TabId) {
    let mut browser = Browser::new();
    let tab = browser.open("https://example.com/garden");
    (browser, tab)
}

fn step(browser: &Browser) -> Option<&CaptureStep> {
    browser.window().capture().map(|capture| &capture.step)
}

fn area(browser: &Browser) -> Option<Rect> {
    match step(browser) {
        Some(CaptureStep::Selecting(selection)) => selection.area,
        other => panic!("not selecting: {other:?}"),
    }
}

fn point(browser: &mut Browser, phase: PointerPhase, x: f32, y: f32) {
    browser.send(CaptureCommand::Pointer(CapturePointer {
        phase,
        position: Point::new(x, y),
    }));
}

fn drag(browser: &mut Browser, from: (f32, f32), to: (f32, f32)) {
    point(browser, PointerPhase::Down, from.0, from.1);
    point(browser, PointerPhase::Move, to.0, to.1);
    point(browser, PointerPhase::Up, to.0, to.1);
}

/// The areas asked to the engine since the last call.
fn captures(browser: &mut Browser) -> Vec<CaptureArea> {
    let effects = browser.take_effects().into_iter();
    effects
        .filter_map(|effect| match effect {
            Effect::Engine(EngineRequest::Capture { area, .. }) => Some(area),
            _ => None,
        })
        .collect()
}

fn files(browser: &mut Browser) -> Vec<FileRequest> {
    browser.take_file_requests()
}

/// A picture of the visible part of the page, waiting for a decision.
fn taken() -> Browser {
    let (mut browser, tab) = on_a_page();
    browser.send(CaptureCommand::Start);
    browser.send(CaptureCommand::TakeVisible);
    browser.report(EngineEvent::Captured {
        tab,
        png: PNG.into(),
    });
    browser.take_effects();
    browser
}

fn last_message(browser: &Browser) -> Option<&Message> {
    browser.window().toasts.last().map(|toast| &toast.message)
}

/// A link of the page floats over it.
fn on_a_preview() -> (Browser, TabId) {
    let (mut browser, _) = on_a_page();
    let url = "https://link.example/".into();
    browser.send(PreviewCommand::Open { url });
    let floating = browser.window().preview.unwrap().tab;
    browser.take_effects();
    (browser, floating)
}

// --- Choosing an area -----------------------------------------------------------------------------

#[test]
fn an_area_is_drawn_whichever_way_the_pointer_goes() {
    let (mut browser, _) = on_a_page();
    browser.send(CaptureCommand::Start);
    drag(&mut browser, (700.0, 500.0), (400.0, 200.0));
    assert_eq!(area(&browser), Some(Rect::new(400.0, 200.0, 300.0, 300.0)));
}

#[test]
fn an_area_stays_on_the_page() {
    let (mut browser, tab) = on_a_page();
    let page = browser.state().placements()[&tab].rect;
    browser.send(CaptureCommand::Start);
    drag(
        &mut browser,
        (page.x + 100.0, page.y + 100.0),
        (-50.0, 5_000.0),
    );
    let expected = Rect::spanning(
        Point::new(page.x, page.y + 100.0),
        Point::new(page.x + 100.0, page.bottom()),
    );
    assert_eq!(area(&browser), Some(expected));
}

#[test]
fn an_area_is_moved_from_its_inside_without_leaving_the_page() {
    let (mut browser, tab) = on_a_page();
    let page = browser.state().placements()[&tab].rect;
    browser.send(CaptureCommand::Start);
    drag(&mut browser, (400.0, 200.0), (600.0, 300.0));
    drag(&mut browser, (500.0, 250.0), (520.0, 280.0));
    assert_eq!(area(&browser), Some(Rect::new(420.0, 230.0, 200.0, 100.0)));
    drag(&mut browser, (500.0, 250.0), (5_000.0, 250.0));
    let moved = area(&browser).unwrap();
    assert!((moved.right() - page.right()).abs() < 0.01);
    assert_eq!(moved.width.to_bits(), 200.0_f32.to_bits());
}

#[test]
fn an_area_is_resized_by_its_handles() {
    let (mut browser, _) = on_a_page();
    browser.send(CaptureCommand::Start);
    drag(&mut browser, (400.0, 200.0), (600.0, 300.0));
    // A few pixels off the corner still catches it.
    drag(&mut browser, (603.0, 302.0), (653.0, 352.0));
    assert_eq!(area(&browser), Some(Rect::new(400.0, 200.0, 250.0, 150.0)));
}

#[test]
fn a_click_outside_forgets_the_area() {
    let (mut browser, _) = on_a_page();
    browser.send(CaptureCommand::Start);
    drag(&mut browser, (400.0, 200.0), (600.0, 300.0));
    drag(&mut browser, (900.0, 600.0), (901.0, 600.0));
    assert_eq!(area(&browser), None);
}

#[test]
fn an_interrupted_gesture_gives_the_previous_area_back() {
    let (mut browser, _) = on_a_page();
    browser.send(CaptureCommand::Start);
    drag(&mut browser, (400.0, 200.0), (600.0, 300.0));
    point(&mut browser, PointerPhase::Down, 900.0, 600.0);
    point(&mut browser, PointerPhase::Move, 700.0, 500.0);
    point(&mut browser, PointerPhase::Cancel, 700.0, 500.0);
    assert_eq!(area(&browser), Some(Rect::new(400.0, 200.0, 200.0, 100.0)));
}

#[test]
fn an_area_is_chosen_with_the_keyboard_alone() {
    let (mut browser, tab) = on_a_page();
    let page = browser.state().placements()[&tab].rect;
    browser.send(CaptureCommand::Start);
    browser.send(CaptureCommand::Nudge(Point::new(10.0, 0.0)));
    let first = area(&browser).unwrap();
    assert!(page.contains(first.center()) && first.width < page.width);
    browser.send(CaptureCommand::Nudge(Point::new(10.0, -10.0)));
    browser.send(CaptureCommand::Stretch(Point::new(20.0, 30.0)));
    let expected = Rect::new(
        first.x + 10.0,
        first.y - 10.0,
        first.width + 20.0,
        first.height + 30.0,
    );
    assert_eq!(area(&browser), Some(expected));
}

// --- Taking the picture ---------------------------------------------------------------------------

#[test]
fn the_area_is_asked_in_pixels_of_the_page() {
    let (mut browser, tab) = on_a_page();
    let page = browser.state().placements()[&tab].rect;
    browser.send(CaptureCommand::Start);
    drag(
        &mut browser,
        (page.x + 20.0, page.y + 30.0),
        (page.x + 220.0, page.y + 130.0),
    );
    browser.take_effects();
    browser.send(CaptureCommand::Take);
    let expected = CaptureArea::Region {
        x: 20,
        y: 30,
        width: 200,
        height: 100,
    };
    assert_eq!(captures(&mut browser), [expected]);
    assert_eq!(step(&browser), Some(&CaptureStep::Waiting));
}

#[test]
fn the_zoom_of_the_page_is_taken_into_account() {
    let (mut browser, tab) = on_a_page();
    let page = browser.state().placements()[&tab].rect;
    browser.arrange(|state| state.pages.get_mut(&tab).unwrap().page.zoom = 2.0);
    browser.send(CaptureCommand::Start);
    drag(
        &mut browser,
        (page.x + 20.0, page.y + 30.0),
        (page.x + 220.0, page.y + 130.0),
    );
    browser.take_effects();
    browser.send(CaptureCommand::Take);
    let expected = CaptureArea::Region {
        x: 10,
        y: 15,
        width: 100,
        height: 50,
    };
    assert_eq!(captures(&mut browser), [expected]);
}

#[test]
fn without_an_area_the_visible_part_is_taken() {
    let (mut browser, _) = on_a_page();
    browser.send(CaptureCommand::Start);
    browser.take_effects();
    browser.send(CaptureCommand::Take);
    assert_eq!(captures(&mut browser), [CaptureArea::Viewport]);
}

#[test]
fn a_whole_page_is_taken_without_going_through_the_selection() {
    let (mut browser, _) = on_a_page();
    browser.take_effects();
    browser.send(CaptureCommand::TakeFullPage);
    assert_eq!(captures(&mut browser), [CaptureArea::FullPage]);
    assert_eq!(step(&browser), Some(&CaptureStep::Waiting));
}

#[test]
fn the_picture_keeps_the_address_of_its_page() {
    let browser = taken();
    let Some(CaptureStep::Done(Picture { png, source, .. })) = step(&browser) else {
        panic!("{:?}", step(&browser));
    };
    assert_eq!(&**png, PNG);
    assert_eq!(source, "https://example.com/garden");
}

#[test]
fn a_page_that_cannot_be_captured_is_explained() {
    let (mut browser, tab) = on_a_page();
    browser.send(CaptureCommand::TakeVisible);
    browser.report(EngineEvent::Captured {
        tab,
        png: Vec::new(),
    });
    assert_eq!(step(&browser), None);
    let problem = Message::Problem(Problem::CaptureFailed);
    assert_eq!(last_message(&browser), Some(&problem));
}

#[test]
fn a_picture_that_comes_after_the_user_gave_up_is_ignored() {
    let (mut browser, tab) = on_a_page();
    browser.send(CaptureCommand::TakeVisible);
    browser.send(CaptureCommand::Cancel);
    browser.report(EngineEvent::Captured {
        tab,
        png: PNG.into(),
    });
    assert_eq!(browser.window().overlay, None);
}

#[test]
fn a_capture_ends_with_its_page() {
    let (mut browser, tab) = on_a_page();
    browser.send(CaptureCommand::Start);
    browser.report(EngineEvent::Closed { tab });
    assert_eq!(browser.window().overlay, None);
}

#[test]
fn pages_of_the_browser_have_no_picture() {
    let mut browser = Browser::new();
    browser.open("solstice://settings/general");
    browser.take_effects();
    for command in [CaptureCommand::Start, CaptureCommand::TakeFullPage] {
        browser.send(command);
        assert_eq!(browser.window().overlay, None);
        assert!(captures(&mut browser).is_empty());
    }
    let problem = Message::Problem(Problem::NothingToCapture);
    assert_eq!(last_message(&browser), Some(&problem));
}

#[test]
fn navigating_does_not_disturb_a_picture_already_taken() {
    let mut browser = taken();
    let tab = browser.active_tab().unwrap();
    browser.load(tab, "https://example.com/next", "");
    assert!(matches!(step(&browser), Some(CaptureStep::Done(_))));
}

// --- Over a preview -------------------------------------------------------------------------------

#[test]
fn over_a_preview_the_area_is_drawn_on_the_preview() {
    let (mut browser, _) = on_a_preview();
    let page = browser.state().preview_rect(browser.window());
    browser.send(CaptureCommand::Start);
    drag(&mut browser, (0.0, page.y + 10.0), (page.x + 50.0, 5_000.0));
    let expected = Rect::spanning(
        Point::new(page.x, page.y + 10.0),
        Point::new(page.x + 50.0, page.bottom()),
    );
    assert_eq!(area(&browser), Some(expected));
}

#[test]
fn over_a_preview_the_picture_is_that_of_the_preview() {
    let (mut browser, floating) = on_a_preview();
    browser.send(CaptureCommand::TakeFullPage);
    let asked = EngineRequest::Capture {
        tab: floating,
        area: CaptureArea::FullPage,
    };
    assert!(browser.take_effects().contains(&Effect::Engine(asked)));
    let png = PNG.into();
    browser.report(EngineEvent::Captured { tab: floating, png });
    let Some(CaptureStep::Done(picture)) = step(&browser) else {
        panic!("no picture");
    };
    assert_eq!(picture.source, "https://link.example/");
}
