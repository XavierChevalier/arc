//! Groups moved through with arrows, sliders, and messages that go away on their own.

use solstice_ui::PointerButton;
use solstice_ui::prelude::*;
use solstice_ui::testing::{Harness, button, key, role};

fn choices(count: u64, arrows: ArrowKeys, tile: f32) -> Harness<(), u64> {
    Harness::of(move || {
        let tiles = (0..count).map(|id| {
            let tile = row().key(("tile", id)).label(format!("{id}")).square(tile);
            tile.shrink(0.0).on_click(id).skip_tab(id != 0)
        });
        let group = row()
            .wrap()
            .align(Align::Start)
            .width(100.0)
            .arrow_keys(arrows)
            .children(tiles);
        column().align(Align::Start).child(group)
    })
}

#[test]
fn a_group_is_a_single_stop_that_arrows_go_through() {
    let mut screen = choices(4, ArrowKeys::HORIZONTAL, 20.0);
    screen.press_key(Key::Tab);
    screen.press_key(Key::ArrowRight);
    screen.press_key(Key::ArrowRight);
    assert!(screen.is_focused(button("2")));
    screen.press_key(Key::Home);
    screen.press_key(Key::ArrowLeft);
    assert!(screen.is_focused(button("3")));
    assert!(!screen.press_key(Key::ArrowDown), "not its business");
    assert_eq!(screen.messages(), [] as [u64; 0]);
}

#[test]
fn an_exclusive_choice_is_made_by_moving() {
    let mut screen = choices(4, ArrowKeys::HORIZONTAL.choosing(), 20.0);
    screen.press_key(Key::Tab);
    screen.press_key(Key::ArrowRight);
    screen.press_key(Key::End);
    assert_eq!(screen.messages(), [1, 3]);
}

#[test]
fn a_grid_is_crossed_in_every_direction() {
    // Five columns of 20 pixels, two rows.
    let mut screen = choices(10, ArrowKeys::GRID, 20.0);
    screen.press_key(Key::Tab);
    screen.press_key(Key::ArrowRight);
    screen.press_key(Key::ArrowDown);
    assert!(screen.is_focused(button("6")));
    screen.press_key(Key::ArrowRight);
    screen.press_key(Key::ArrowUp);
    assert!(screen.is_focused(button("2")));
    screen.press_key(Key::ArrowUp);
    assert!(screen.is_focused(button("2")), "nothing above");
}

fn slider(value: &f32) -> Element<f32> {
    let adjustable = Adjustable::new(*value, 0.0..=10.0).step(0.5).inset(5.0);
    let slider = row().key("slider").label("Volume").size(110.0, 20.0);
    column()
        .align(Align::Start)
        .child(slider.adjustable(adjustable, |value| value))
}

fn volume(value: f32) -> Harness<f32, f32> {
    Harness::new(value, slider).on_message(|value, new| *value = new)
}

fn near(actual: f32, expected: f32) -> bool {
    (actual - expected).abs() < 1e-4
}

#[test]
fn a_slider_follows_the_pointer() {
    let mut screen = volume(0.0);
    screen.move_pointer(55.0, 10.0);
    screen.press_button(PointerButton::Primary);
    assert!(near(*screen.state(), 5.0), "at once");
    screen.move_pointer(77.0, 300.0);
    assert!(
        near(*screen.state(), 7.0),
        "rounded to a step: {}",
        screen.state()
    );
    screen.move_pointer(900.0, 10.0);
    assert!(near(*screen.state(), 10.0));
    screen.release_button(PointerButton::Primary);
    screen.move_pointer(10.0, 10.0);
    assert!(near(*screen.state(), 10.0));
}

#[test]
fn a_slider_obeys_the_keyboard() {
    let mut screen = volume(5.0);
    screen.press_key(Key::Tab);
    screen.press_key(Key::ArrowRight);
    assert!(near(*screen.state(), 5.5));
    screen.press_key(Key::PageDown);
    assert!(near(*screen.state(), 0.5));
    screen.press_key(Key::End);
    assert!(near(*screen.state(), 10.0));
    screen.take_messages();
    screen.press_key(Key::ArrowUp);
    assert_eq!(screen.messages(), [] as [f32; 0], "nothing changed");
    assert_eq!(screen.find(role(Role::Slider)).name, "Volume");
}

fn passing(shown: &bool) -> Element<&'static str> {
    let toast = row()
        .key("toast")
        .size(100.0, 30.0)
        .label("Saved")
        .expires_after(3000.0, "gone");
    column()
        .align(Align::Start)
        .children(shown.then_some(toast))
}

#[test]
fn a_passing_message_asks_to_go() {
    let mut screen = Harness::new(true, passing).on_message(|shown, _| *shown = false);
    screen.advance(2900.0);
    assert!(screen.exists("Saved"));
    screen.advance(200.0);
    assert!(!screen.exists("Saved"));
    screen.advance(5000.0);
    assert_eq!(screen.messages(), ["gone"], "only once");
    assert!(screen.is_idle());
}

#[test]
fn a_message_being_read_waits() {
    let mut screen = Harness::new(true, passing);
    screen.advance(1000.0);
    screen.hover(key("toast"));
    screen.refresh();
    screen.advance(10_000.0);
    assert_eq!(screen.messages(), [] as [&str; 0]);
    screen.leave();
    screen.refresh();
    screen.advance(1500.0);
    assert_eq!(screen.messages(), [] as [&str; 0]);
    screen.advance(600.0);
    assert_eq!(screen.messages(), ["gone"]);
}
