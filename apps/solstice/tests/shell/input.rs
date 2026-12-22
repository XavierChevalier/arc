//! The pointer, the wheel, input methods and files.

use crate::support::Bench;
use solstice_app::WindowInput;
use solstice_application::effect::WindowRequest;
use solstice_application::ports::engine::{self, EngineRequest, PageInput};
use solstice_domain::geometry::{Point, Rect};
use solstice_ui::input::{Cursor, Input, PointerButton, WheelDelta};
use std::path::PathBuf;

const PAGE: &str = "https://example.com/";

/// A page on screen, with the pointer at 100, 50 in it.
fn over_a_page() -> (Bench, Rect) {
    let mut bench = Bench::new();
    let tab = bench.open(PAGE);
    let place = bench.place_of(tab);
    bench.hover(place.x + 100.0, place.y + 50.0);
    bench.settle();
    bench.take_inputs();
    (bench, place)
}

#[test]
fn a_page_receives_the_pointer_where_it_is_in_the_page() {
    let (mut bench, _) = over_a_page();
    bench.click();
    let [
        PageInput::PointerPressed {
            position, button, ..
        },
        PageInput::PointerReleased { .. },
    ] = &bench.take_inputs()[..]
    else {
        panic!("a press and a release");
    };
    assert_eq!(*position, Point::new(100.0, 50.0));
    assert_eq!(*button, engine::Button::Left);
}

#[test]
fn a_storm_of_moves_reaches_the_page_as_one() {
    let (mut bench, place) = over_a_page();
    for step in 0..50 {
        bench.hover(place.x + step as f32, place.y + 9.0);
    }
    assert!(bench.take_inputs().is_empty());
    bench.browser.step();
    let inputs = bench.take_inputs();
    let [PageInput::PointerMoved { position, .. }] = &inputs[..] else {
        panic!("one move: {inputs:?}");
    };
    assert_eq!(*position, Point::new(49.0, 9.0));
}

#[test]
fn a_press_does_not_overtake_the_move_before_it() {
    let (mut bench, place) = over_a_page();
    bench.hover(place.x + 7.0, place.y + 7.0);
    bench.input(Input::PointerPressed(PointerButton::Primary));
    let inputs = bench.take_inputs();
    let [
        PageInput::PointerMoved { .. },
        PageInput::PointerPressed { position, .. },
    ] = &inputs[..]
    else {
        panic!("a move, then a press: {inputs:?}");
    };
    assert_eq!(*position, Point::new(7.0, 7.0));
}

#[test]
fn the_wheel_reaches_the_page_without_waiting() {
    let (mut bench, _) = over_a_page();
    bench.input(Input::Wheel(WheelDelta::Pixels { x: 0.0, y: -30.0 }));
    let inputs = bench.take_inputs();
    let [PageInput::Wheel { delta, precise, .. }] = &inputs[..] else {
        panic!("one turn of the wheel: {inputs:?}");
    };
    assert_eq!((*delta, *precise), (Point::new(0.0, -30.0), true));
}

#[test]
fn the_side_buttons_of_the_mouse_are_not_for_pages() {
    let (mut bench, _) = over_a_page();
    for button in [PointerButton::Back, PointerButton::Forward] {
        bench.input(Input::PointerPressed(button));
        bench.input(Input::PointerReleased(button));
    }
    assert!(bench.take_inputs().is_empty());
}

#[test]
fn over_a_page_the_pointer_has_the_shape_the_page_wants() {
    let (mut bench, _) = over_a_page();
    bench.engine.borrow_mut().cursor = engine::Cursor::Crosshair;
    bench.run(100);
    assert_eq!(bench.frame().cursor, Cursor::Crosshair);
    bench.hover(1.0, 1.0);
    bench.browser.step();
    assert_eq!(bench.frame().cursor, Cursor::Default);
}

#[test]
fn text_typed_in_a_page_is_composed_next_to_its_caret() {
    let (mut bench, place) = over_a_page();
    bench.engine.borrow_mut().composition = Some(Rect::new(10.0, 20.0, 1.0, 16.0));
    bench.run(100);
    let caret = bench.frame().text_area.unwrap().caret;
    assert_eq!((caret.x, caret.y), (place.x + 10.0, place.y + 20.0));

    let text = "かな".to_owned();
    let cursor = Some((3, 6));
    bench.input(Input::ImePreedit {
        text: text.clone(),
        cursor,
    });
    bench.input(Input::ImeCommit("仮名".into()));
    let composed = PageInput::Compose { text, cursor };
    let committed = PageInput::Commit {
        text: "仮名".into(),
    };
    assert_eq!(bench.take_inputs(), [composed, committed]);
}

#[test]
fn files_dropped_on_a_page_are_for_the_page() {
    let (mut bench, _) = over_a_page();
    let paths = vec![PathBuf::from("/tmp/photo.png")];
    bench.input(Input::FilesDropped(paths.clone()));
    let position = Point::new(100.0, 50.0);
    assert_eq!(
        bench.take_inputs(),
        [PageInput::DropFiles { position, paths }]
    );
}

#[test]
fn files_dropped_beside_the_page_are_opened() {
    let (mut bench, _) = over_a_page();
    let file = bench.root.path().join("notes.html");
    std::fs::write(&file, "<h1>Notes</h1>").unwrap();
    bench.hover(1.0, 1.0);
    bench.take_requests();
    bench.input(Input::FilesDropped(vec![file.clone()]));
    let opened = bench.take_requests().into_iter().find_map(|request| {
        let EngineRequest::Open { url, .. } = request else {
            return None;
        };
        Some(url)
    });
    let file = file.canonicalize().unwrap();
    assert_eq!(opened, Some(format!("file://{}", file.display())));
}

/// Presses the empty area of the sidebar, below the tabs.
fn hold_the_window() -> (Bench, (f32, f32)) {
    let mut bench = Bench::new();
    let sidebar = bench.browser.shell.state().layout(bench.window()).sidebar;
    let sidebar = sidebar.expect("a sidebar");
    let place = (sidebar.x + 10.0, sidebar.bottom() - 90.0);
    bench.hover(place.0, place.1);
    bench.browser.step();
    bench.input(Input::PointerPressed(PointerButton::Primary));
    (bench, place)
}

fn asked(bench: &Bench, request: &WindowRequest) -> bool {
    bench.frame().requests.contains(request)
}

#[test]
fn a_window_held_by_an_empty_area_follows_the_pointer() {
    let (mut bench, _) = hold_the_window();
    assert!(!asked(&bench, &WindowRequest::StartMoving));
    bench.hover(200.0, 300.0);
    bench.browser.step();
    assert!(asked(&bench, &WindowRequest::StartMoving));
}

#[test]
fn a_hand_that_shakes_does_not_move_the_window() {
    let (mut bench, (x, y)) = hold_the_window();
    bench.hover(x + 2.0, y - 2.0);
    bench.browser.step();
    assert!(!asked(&bench, &WindowRequest::StartMoving));
}

#[test]
fn a_double_click_on_an_empty_area_enlarges_the_window_without_moving_it() {
    let (mut bench, _) = hold_the_window();
    bench.input(Input::PointerReleased(PointerButton::Primary));
    assert!(!asked(&bench, &WindowRequest::ToggleMaximized));
    bench.click();
    assert!(asked(&bench, &WindowRequest::ToggleMaximized));
    assert!(!asked(&bench, &WindowRequest::StartMoving));
}

#[test]
fn a_window_moved_twice_in_a_hurry_is_not_enlarged() {
    let (mut bench, (x, y)) = hold_the_window();
    for _ in 0..2 {
        bench.hover(x + 50.0, y);
        bench.browser.step();
        // The window followed the pointer, and the system kept the release for itself.
        bench.hover(x, y);
        bench.browser.step();
        bench.input(Input::PointerPressed(PointerButton::Primary));
    }
    assert!(!asked(&bench, &WindowRequest::ToggleMaximized));
}

#[test]
fn moving_the_window_leaves_no_button_held_behind() {
    let (mut bench, _) = hold_the_window();
    let tab = bench.open(PAGE);
    let place = bench.place_of(tab);
    bench.take_inputs();
    // The system never said that the button was released.
    bench.hover(place.x + 5.0, place.y + 5.0);
    bench.browser.step();
    let inputs = bench.take_inputs();
    let [PageInput::PointerMoved { buttons, .. }] = &inputs[..] else {
        panic!("one move: {inputs:?}");
    };
    assert!(!buttons.left);
}

#[test]
fn closing_the_last_window_ends_the_program_except_on_macos() {
    let mut bench = Bench::new();
    let window = bench.window_id();
    let browser = &mut bench.browser;
    let closed = WindowInput::CloseRequested;
    browser.shell.input(&mut browser.host, window, closed);
    let outlives_its_windows = cfg!(target_os = "macos");
    assert_eq!(bench.browser.host.has_quit, !outlives_its_windows);
    assert!(bench.browser.host.windows.is_empty());
}
