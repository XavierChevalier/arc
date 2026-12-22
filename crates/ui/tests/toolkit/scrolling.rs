//! Content larger than what is shown.

use crate::support::{BLUE, RED, assert_rect, quad_filled, quads};
use solstice_ui::prelude::*;
use solstice_ui::testing::{Harness, key};
use solstice_ui::{Input, PointerButton, WheelDelta};

type Msg = &'static str;

/// Thirty rows of 20 pixels in a box of 100.
fn list(rows: &u64) -> Element<Msg> {
    let rows = (0..*rows).map(|id| {
        row()
            .key(("row", id))
            .height(20.0)
            .child(format!("Row {id}"))
    });
    column().align(Align::Start).child(
        column()
            .key("list")
            .size(200.0, 100.0)
            .scroll_y()
            .children(rows),
    )
}

fn screen() -> Harness<u64, Msg> {
    Harness::new(30, list)
}

/// How far the list is scrolled.
fn position<S>(screen: &Harness<S, Msg>) -> f32 {
    screen.bounds(key("list")).y - screen.bounds(key(("row", 0))).y
}

pub(crate) fn near(actual: f32, expected: f32) -> bool {
    (actual - expected).abs() < 0.6
}

#[test]
fn rows_keep_their_height_even_if_there_is_no_room() {
    let screen = screen();
    assert_rect(screen.bounds(key(("row", 29))), 0.0, 580.0, 200.0, 20.0);
    assert!(!screen.find(key(("row", 29))).visible);
}

#[test]
fn a_touchpad_moves_the_content_at_once() {
    let mut screen = screen();
    screen.swipe(key("list"), 0.0, -30.0);
    assert!(near(position(&screen), 30.0));
    screen.swipe(key("list"), 0.0, 10.0);
    assert!(near(position(&screen), 20.0));
}

#[test]
fn a_wheel_moves_the_content_smoothly_and_adds_up() {
    let mut screen = screen();
    screen.wheel(key("list"), -1.0);
    assert!(position(&screen) < 20.0);
    screen.advance(30.0);
    screen.wheel(key("list"), -1.0);
    screen.settle();
    assert!(near(position(&screen), 80.0));
}

#[test]
fn content_stops_at_both_ends() {
    let mut screen = screen();
    screen.swipe(key("list"), 0.0, 500.0);
    assert!(near(position(&screen), 0.0));
    screen.swipe(key("list"), 0.0, -5000.0);
    assert!(near(position(&screen), 500.0));
}

#[test]
fn a_list_that_becomes_shorter_does_not_show_emptiness() {
    let mut screen = screen();
    screen.swipe(key("list"), 0.0, -5000.0);
    screen.set(|rows| *rows = 10);
    assert!(near(position(&screen), 100.0));
    screen.set(|rows| *rows = 2);
    assert!(near(position(&screen), 0.0));
}

#[test]
fn the_position_survives_an_unrelated_change() {
    let mut screen = screen();
    screen.swipe(key("list"), 0.0, -40.0);
    screen.set(|rows| *rows = 31);
    assert!(near(position(&screen), 40.0));
}

/// A list of 20 rows with one at the top that scrolls too.
fn nested() -> Element<Msg> {
    let rows =
        |family: &'static str| (0..20_u64).map(move |id| row().key((family, id)).height(20.0));
    let inner = column()
        .key("inner")
        .height(60.0)
        .scroll_y()
        .children(rows("inner row"));
    column()
        .key("outer")
        .height(100.0)
        .scroll_y()
        .on_wheel(|_| "sideways")
        .child(inner)
        .children(rows("outer row"))
}

#[test]
fn the_innermost_content_scrolls_first_and_keeps_the_gesture() {
    let mut screen = Harness::of(nested);
    let inner = |screen: &Harness<(), Msg>| screen.bounds(key(("inner row", 0))).y;
    let outer = |screen: &Harness<(), Msg>| screen.bounds(key("inner")).y;
    screen.move_pointer(50.0, 30.0);
    let swipe = |screen: &mut Harness<(), Msg>, y: f32| {
        screen.input(Input::Wheel(WheelDelta::Pixels { x: 0.0, y }));
    };
    swipe(&mut screen, -1000.0);
    assert!(near(inner(&screen), -340.0));
    screen.advance(50.0);
    swipe(&mut screen, -30.0);
    assert!(near(outer(&screen), 0.0), "the same gesture goes on");
    screen.advance(500.0);
    swipe(&mut screen, -30.0);
    assert!(
        near(outer(&screen), -30.0),
        "another one goes to what is around"
    );
}

#[test]
fn a_sideways_swipe_is_not_for_a_vertical_list() {
    let mut screen = Harness::of(nested);
    screen.move_pointer(50.0, 30.0);
    screen.input(Input::Wheel(WheelDelta::Pixels { x: 30.0, y: 4.0 }));
    assert_eq!(screen.messages(), ["sideways"]);
    assert!(near(screen.bounds(key(("inner row", 0))).y, 0.0));
}

#[test]
fn a_wheel_with_shift_goes_sideways() {
    let mut screen = Harness::<_, Msg>::of(|| {
        let tiles = (0..20_u64).map(|id| row().key(("tile", id)).width(50.0));
        column().child(
            row()
                .key("strip")
                .size(100.0, 40.0)
                .scroll_x()
                .children(tiles),
        )
    });
    screen.hover(key("strip"));
    let shift = Modifiers::SHIFT;
    screen.input(Input::ModifiersChanged(shift));
    screen.input(Input::Wheel(WheelDelta::Lines { x: 0.0, y: -1.0 }));
    screen.settle();
    assert!(near(screen.bounds(key(("tile", 0))).x, -40.0));
}

/// The bar, while it shows.
fn bar<S>(screen: &Harness<S, Msg>) -> Option<Rect> {
    let mut quads = quads(screen.scene()).into_iter();
    quads
        .find(|quad| quad.rect.width < 10.0)
        .map(|quad| quad.rect)
}

#[test]
fn a_bar_shows_where_we_are_then_fades() {
    let mut screen = screen();
    assert_eq!(bar(&screen), None);
    screen.swipe(key("list"), 0.0, -250.0);
    screen.advance(200.0);
    let thumb = bar(&screen).unwrap();
    assert!((thumb.center()[1] - 50.0).abs() < 1.0, "halfway: {thumb:?}");
    assert!(thumb.right() <= 200.0);
    screen.advance(2000.0);
    assert_eq!(bar(&screen), None);
    assert!(screen.is_idle());
}

#[test]
fn content_that_fits_has_no_bar() {
    let mut screen = Harness::new(3, list);
    screen.move_pointer(196.0, 50.0);
    screen.swipe(key("list"), 0.0, -250.0);
    screen.advance(100.0);
    assert_eq!(bar(&screen), None);
}

#[test]
fn the_bar_can_be_dragged_from_one_end_to_the_other() {
    let mut screen = screen();
    screen.move_pointer(196.0, 5.0);
    screen.advance(200.0);
    let thumb = bar(&screen).expect("the pointer brings it out");
    screen.press_button(PointerButton::Primary);
    screen.move_pointer(196.0, 5.0 + (96.0 - thumb.height) / 2.0);
    assert!(
        (position(&screen) - 250.0).abs() < 2.0,
        "{}",
        position(&screen)
    );
    screen.move_pointer(500.0, 400.0);
    assert!(near(position(&screen), 500.0), "the pointer may go away");
    screen.release_button(PointerButton::Primary);
    screen.move_pointer(196.0, 5.0);
    assert!(near(position(&screen), 500.0), "released");
}

#[test]
fn pressing_beside_the_bar_goes_there() {
    let mut screen = screen();
    screen.click_at(196.0, 50.0);
    assert!((position(&screen) - 250.0).abs() < 2.0);
}

#[test]
fn a_row_can_be_brought_into_view_by_its_key() {
    let mut screen = screen();
    screen.ui().reveal(("row", 10));
    screen.refresh();
    screen.settle();
    assert!(
        near(position(&screen), 120.0),
        "just enough: {}",
        position(&screen)
    );
    screen.ui().reveal(("row", 8));
    screen.refresh();
    screen.settle();
    assert!(near(position(&screen), 120.0), "already visible");
    screen.ui().reveal(("row", 2));
    screen.refresh();
    screen.settle();
    assert!(near(position(&screen), 40.0));
}

#[test]
fn the_selected_row_follows_the_arrows_into_view() {
    let mut screen = Harness::<_, Msg>::new(0_u64, |selected: &u64| {
        let selected = *selected;
        let rows =
            (0..30).map(move |id| row().key(("row", id)).height(20.0).revealed(id == selected));
        column().child(column().key("list").height(100.0).scroll_y().children(rows))
    });
    screen.set(|selected| *selected = 20);
    screen.settle();
    assert!(near(position(&screen), 320.0));
}

#[test]
fn moving_the_focus_scrolls_to_it() {
    let mut screen = Harness::of(|| {
        let rows = (0..30_u64).map(|id| {
            row()
                .key(("row", id))
                .height(20.0)
                .label("Row")
                .on_click("row")
        });
        column().child(column().key("list").height(100.0).scroll_y().children(rows))
    });
    for _ in 0..8 {
        screen.press_key(Key::Tab);
    }
    screen.settle();
    assert!(near(position(&screen), 60.0), "{}", position(&screen));
    let focused = screen.focused().unwrap();
    assert!(focused.visible && focused.bounds.bottom() <= 100.5);
}

#[test]
fn the_keyboard_scrolls_what_has_nothing_to_focus() {
    let mut screen = screen();
    screen.press_key(Key::Tab);
    assert_eq!(screen.focused().unwrap().key, Some("list".into()));
    let after = |screen: &mut Harness<u64, Msg>, key: Key| {
        assert!(screen.press_key(key));
        screen.settle();
        position(screen)
    };
    assert!(near(after(&mut screen, Key::ArrowDown), 40.0));
    assert!(near(after(&mut screen, Key::PageDown), 127.5));
    assert!(near(after(&mut screen, Key::End), 500.0));
    assert!(near(after(&mut screen, Key::Home), 0.0));
    assert!(!screen.press_key(Key::ArrowUp), "there is nothing above");
}

/// Three sections with a header of 20 pixels and five rows of 20.
fn sections() -> Element<Msg> {
    let sections = (0..3_u64).map(|section| {
        let rows = (0..5_u64).map(|id| row().key(("row", id)).height(20.0).fill(RED));
        column()
            .key(("section", section))
            .child(
                row()
                    .key("header")
                    .height(20.0)
                    .fill(BLUE)
                    .sticky()
                    .on_click("header"),
            )
            .children(rows)
    });
    column().child(
        column()
            .key("list")
            .height(100.0)
            .scroll_y()
            .children(sections),
    )
}

#[test]
fn a_header_stays_until_its_section_is_gone() {
    let mut screen = Harness::of(sections);
    let header = |screen: &Harness<(), Msg>, section: u64| {
        screen
            .bounds(key("header").within(key(("section", section))))
            .y
    };
    screen.swipe(key("list"), 0.0, -50.0);
    assert!(near(header(&screen, 0), 0.0));
    screen.swipe(key("list"), 0.0, -60.0);
    assert!(
        near(header(&screen, 0), -10.0),
        "pushed by the end of its section"
    );
    screen.swipe(key("list"), 0.0, -20.0);
    assert!(near(header(&screen, 1), 0.0));
}

#[test]
fn a_header_is_above_the_rows_that_pass_under_it() {
    let mut screen = Harness::of(sections);
    screen.swipe(key("list"), 0.0, -30.0);
    screen.click_at(50.0, 10.0);
    assert_eq!(screen.messages(), ["header"]);
    let last = quads(screen.scene())
        .into_iter()
        .rfind(|quad| quad.rect.y <= 10.0 && quad.rect.bottom() > 10.0);
    assert_eq!(
        last.map(|quad| &quad.fill),
        quad_filled(screen.scene(), BLUE).map(|quad| &quad.fill)
    );
}
