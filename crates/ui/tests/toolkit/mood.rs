//! The light of a window that changes, and the colours that go with it.

use crate::support::quads;
use solstice_ui::prelude::*;
use solstice_ui::scene::Fill;
use solstice_ui::testing::Harness;

#[derive(Clone, Copy, Debug)]
struct Room {
    night: bool,
    chosen: bool,
}

const DAY: Room = Room {
    night: false,
    chosen: false,
};

/// A thing that is still, one that has a movement of its own, and one that shows a choice.
fn room(room: &Room) -> Element<()> {
    let light = if room.night {
        Color::BLACK
    } else {
        Color::WHITE
    };
    let thing = || row().square(10.0).fill(light);
    let lamp = if room.chosen { Color::BLACK } else { light };
    row()
        .mood(room.night.into(), motion::SIDEBAR)
        .child(thing())
        .child(thing().transition(motion::TOUCH))
        .child(row().square(10.0).fill(lamp))
}

/// How light the three things are.
fn lights(screen: &Harness<Room, ()>) -> Vec<f32> {
    let quads = quads(screen.scene());
    let light = |fill: &Fill| match fill {
        Fill::Solid(color) => color.r,
        Fill::Linear { .. } => f32::NAN,
    };
    quads.iter().map(|quad| light(&quad.fill)).collect()
}

#[test]
fn every_colour_goes_with_the_light() {
    let mut screen = Harness::new(DAY, room);
    screen.set(|room| room.night = true);
    screen.advance(70.0);
    let lights = lights(&screen);
    let first = lights[0];
    assert!((0.2..0.95).contains(&first), "{first}");
    assert!(
        lights.iter().all(|light| (light - first).abs() < 0.001),
        "{lights:?}"
    );
}

#[test]
fn a_light_that_turns_back_goes_on_from_where_it_is() {
    let mut screen = Harness::new(DAY, room);
    screen.set(|room| room.night = true);
    screen.advance(70.0);
    let before = lights(&screen)[0];
    screen.set(|room| room.night = false);
    assert!((lights(&screen)[0] - before).abs() < 0.02);
    screen.settle();
    assert_eq!(lights(&screen), [1.0; 3]);
}

#[test]
fn a_colour_that_changes_for_another_reason_does_not_wait() {
    let mut screen = Harness::new(DAY, room);
    screen.set(|room| room.chosen = true);
    assert_eq!(lights(&screen), [1.0, 1.0, 0.0]);
    assert!(screen.is_idle());
}

#[test]
fn a_choice_made_while_the_light_changes_shows_at_once() {
    let mut screen = Harness::new(DAY, room);
    screen.set(|room| room.night = true);
    screen.advance(70.0);
    screen.set(|room| room.chosen = true);
    screen.settle();
    assert_eq!(lights(&screen), [0.0; 3]);
    screen.set(|room| room.night = false);
    screen.settle();
    assert_eq!(lights(&screen), [1.0, 1.0, 0.0]);
}

#[test]
fn with_less_motion_the_light_changes_at_once() {
    let mut screen = Harness::new(DAY, room);
    screen.ui().set_reduced_motion(true);
    screen.set(|room| room.night = true);
    assert_eq!(lights(&screen), [0.0; 3]);
}
