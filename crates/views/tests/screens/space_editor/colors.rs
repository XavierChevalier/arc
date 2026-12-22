//! The wheel, the brightness of each colour, and the light.

use super::{draft, editing, editing_with, editor};
use crate::support::Screen;
use solstice_domain::theme::{MAX_COLORS, Rgb, WheelPosition};
use solstice_ui::PointerButton;
use solstice_ui::prelude::{Key, Role};
use solstice_ui::testing::{Query, button, role};

fn well(rank: usize) -> Query {
    role(Role::ColorWell).named(format!("Colour {rank}"))
}

fn slider(name: &str) -> Query {
    role(Role::Slider).named(name)
}

fn colors(screen: &Screen) -> Vec<Rgb> {
    draft(screen).theme.colors
}

/// How far the colour is from the grey in the middle of the wheel.
fn saturation(color: Rgb) -> f32 {
    let place = WheelPosition::of(color);
    place.x.hypot(place.y)
}

#[test]
fn dragging_a_handle_out_gives_a_stronger_colour_of_the_same_brightness() {
    for rank in 0..2 {
        let mut screen = editing();
        let before = colors(&screen);
        let place = WheelPosition::of(before[rank]);
        let out = 30.0 / place.x.hypot(place.y);
        screen.drag_by(well(rank + 1), place.x * out, place.y * out);
        let mut after = colors(&screen);
        assert!(saturation(after[rank]) > saturation(before[rank]) + 0.1);
        assert!((after[rank].lightness() - before[rank].lightness()).abs() < 0.03);
        after[rank] = before[rank];
        assert_eq!(after, before, "the others stay");
    }
}

#[test]
fn a_press_on_the_wheel_brings_the_nearest_handle_there() {
    let mut screen = editing();
    let before = colors(&screen);
    let third = screen.bounds(well(3)).center();
    let target = [third[0] - 14.0, third[1] - 22.0];
    screen.click_at(target[0], target[1]);
    let after = colors(&screen);
    assert_eq!(after[..2], before[..2]);
    assert_ne!(after[2], before[2]);
    screen.settle();
    let there = screen.bounds(well(3)).center();
    let missed = (there[0] - target[0]).hypot(there[1] - target[1]);
    assert!(missed < 3.0, "{target:?} {there:?}");
}

#[test]
fn the_handle_brought_by_a_press_stays_with_the_pointer_near_another_one() {
    let mut screen = editing();
    let before = colors(&screen);
    let [from, to] = [3, 2].map(|rank| screen.bounds(well(rank)).center());
    screen.move_pointer(from[0] - 14.0, from[1] - 14.0);
    screen.press_button(PointerButton::Primary);
    // Past the second handle, which must not be caught on the way.
    let end = [to[0] + 16.0, to[1] - 20.0];
    for step in 1..=10 {
        let share = step as f32 / 10.0;
        let [x, y] =
            [0, 1].map(|axis| from[axis] + 14.0 * (1.0 - share) + share * (end[axis] - from[axis]));
        screen.move_pointer(x, y);
    }
    screen.release_button(PointerButton::Primary);
    screen.settle();
    assert_eq!(colors(&screen)[..2], before[..2]);
    let there = screen.bounds(well(3)).center();
    assert!(
        (there[0] - end[0]).hypot(there[1] - end[1]) < 4.0,
        "{there:?} {end:?}"
    );
}

#[test]
fn the_window_follows_the_handle_while_it_moves() {
    let mut screen = editing();
    let palette = |screen: &Screen| {
        let browser = screen.state();
        browser.state().palette(browser.window())
    };
    let before = palette(&screen);
    screen.drag_by(well(2), -40.0, 20.0);
    assert_ne!(palette(&screen), before);
}

#[test]
fn arrows_move_a_handle() {
    let mut screen = editing();
    let before = screen.bounds(well(1)).center();
    for _ in 0..40 {
        if screen.is_focused(well(1)) {
            break;
        }
        screen.press_key(Key::Tab);
    }
    screen.press_key(Key::ArrowRight);
    screen.press_key(Key::ArrowRight);
    screen.settle();
    let after = screen.bounds(well(1)).center();
    assert!(after[0] > before[0] + 4.0, "{before:?} {after:?}");
    assert!((after[1] - before[1]).abs() < 4.0);
}

#[test]
fn a_colour_can_be_made_brighter_without_changing_its_hue() {
    let mut screen = editing();
    let before = colors(&screen)[0];
    let slider = slider("Brightness of colour 1");
    for _ in 0..60 {
        if screen.is_focused(&slider) {
            break;
        }
        screen.press_key(Key::Tab);
    }
    for _ in 0..5 {
        screen.press_key(Key::ArrowRight);
    }
    let after = colors(&screen)[0];
    assert!(after.lightness() > before.lightness() + 0.02);
    let [old, new] = [before, after].map(WheelPosition::of);
    let turn = (old.y.atan2(old.x) - new.y.atan2(new.x)).abs();
    assert!(turn < 0.1, "{turn}");
}

#[test]
fn a_sky_has_from_one_to_three_colours() {
    let mut screen = editing();
    let add = button("Add a colour").within(editor());
    assert_eq!(colors(&screen).len(), MAX_COLORS);
    assert!(!screen.exists(&add));
    screen.click(button("Remove colour 2"));
    screen.settle();
    screen.click(button("Remove colour 2"));
    screen.settle();
    assert_eq!(colors(&screen).len(), 1);
    assert!(!screen.exists(button("Remove colour 1")), "one must stay");
    let kept = colors(&screen)[0];
    screen.click(&add);
    let added = colors(&screen);
    assert_eq!((added.len(), added[0]), (2, kept));
    assert_ne!(added[1], kept);
}

#[test]
fn strength_and_grain_follow_their_sliders() {
    let mut screen = editing();
    let before = draft(&screen).theme;
    screen.drag_by(slider("Grain"), 400.0, 0.0);
    screen.drag_by(slider("Strength"), -400.0, 0.0);
    let after = draft(&screen).theme;
    assert!((after.grain - 1.0).abs() < 1e-3 && after.grain > before.grain);
    assert!(after.intensity < 1e-3 && after.intensity < before.intensity);
}

#[test]
fn the_light_turns_with_the_dial() {
    let mut screen = editing_with("clear-noon");
    let dial = slider("Direction of the light");
    for _ in 0..60 {
        if screen.is_focused(&dial) {
            break;
        }
        screen.press_key(Key::Tab);
    }
    let before = draft(&screen).theme.angle;
    screen.press_key(Key::ArrowRight);
    let after = draft(&screen).theme.angle;
    assert!((after - before).rem_euclid(360.0) > 1.0);
    // The pointer says where the light comes from: here, straight from the right.
    let bounds = screen.bounds(&dial);
    let [x, y] = bounds.center();
    screen.click_at(x + bounds.width / 2.0 - 2.0, y);
    assert!((draft(&screen).theme.angle - 90.0).abs() < 6.0);
}
