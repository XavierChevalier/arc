//! What an element shows and does while something is carried over it.

use crate::support::{RED, quad_filled};
use solstice_ui::PointerButton;
use solstice_ui::prelude::*;
use solstice_ui::scene::{Command, Corners, Fill, Quad, Scene};
use solstice_ui::testing::{Harness, key};

#[derive(Clone, Debug, PartialEq)]
enum Msg {
    Rested,
    Dropped,
}

struct Tab;

/// A tab, a list that shows where a tab would land, and a folder in it that opens by itself.
fn view(_: &()) -> Element<Msg> {
    let tab = row().key("tab").size(100.0, 30.0).draggable(Tab);
    let word = row().key("word").size(100.0, 30.0).draggable("word");
    let folder = row()
        .key("folder")
        .size(100.0, 40.0)
        .on_carried_rest::<Tab>(500.0, Msg::Rested);
    let list = column()
        .key("list")
        .size(100.0, 200.0)
        .drop_line(|tab: Carried<'_, Tab>, scene| line(tab.spot.position.y, scene))
        .on_drop(|_: Carried<'_, Tab>| Msg::Dropped)
        .child(folder);
    column()
        .align(Align::Start)
        .child(tab)
        .child(word)
        .child(list)
}

fn line(y: f32, scene: &mut Scene) {
    scene.push(Command::Quad(Quad {
        rect: Rect::new(0.0, y, 100.0, 2.0),
        corners: Corners::default(),
        fill: Fill::Solid(RED),
        border: None,
        shadow: None,
    }));
}

fn carry(what: &'static str, x: f32, y: f32) -> Harness<(), Msg> {
    let mut screen = Harness::new((), view);
    screen.hover(key(what));
    screen.press_button(PointerButton::Primary);
    screen.move_pointer(60.0, 50.0);
    screen.move_pointer(x, y);
    screen
}

#[test]
fn a_hint_shows_where_the_thing_would_land() {
    let mut screen = carry("tab", 50.0, 150.0);
    let hint = quad_filled(screen.scene(), RED).map(|quad| quad.rect.y);
    assert_eq!(hint, Some(150.0));
    screen.move_pointer(300.0, 150.0);
    assert!(quad_filled(screen.scene(), RED).is_none());
}

#[test]
fn a_hint_is_seen_over_the_copy_that_is_carried() {
    let screen = carry("tab", 50.0, 150.0);
    let hint =
        |command: &Command| matches!(command, Command::Quad(quad) if quad.fill == Fill::Solid(RED));
    let commands = &screen.scene().commands;
    let copy = commands.iter().rposition(|it| matches!(it, Command::Pop));
    assert!(commands.iter().position(hint) > copy);
}

#[test]
fn a_hint_vanishes_once_the_thing_is_dropped() {
    let mut screen = carry("tab", 50.0, 150.0);
    screen.release_button(PointerButton::Primary);
    assert!(quad_filled(screen.scene(), RED).is_none());
    assert_eq!(screen.take_messages(), [Msg::Dropped]);
}

#[test]
fn things_of_another_type_get_no_hint() {
    let screen = carry("word", 50.0, 150.0);
    assert!(quad_filled(screen.scene(), RED).is_none());
}

#[test]
fn a_folder_opens_when_a_thing_stays_over_it() {
    let mut screen = carry("tab", 50.0, 80.0);
    screen.advance(400.0);
    // Trembling is still staying.
    screen.move_pointer(52.0, 84.0);
    assert_eq!(screen.take_messages(), []);
    screen.advance(150.0);
    assert_eq!(screen.take_messages(), [Msg::Rested]);
    screen.advance(5_000.0);
    assert_eq!(screen.take_messages(), [], "said once is enough");
}

#[test]
fn leaving_the_folder_starts_the_wait_again() {
    let mut screen = carry("tab", 50.0, 80.0);
    screen.advance(400.0);
    screen.move_pointer(50.0, 200.0);
    screen.move_pointer(50.0, 80.0);
    screen.advance(200.0);
    assert_eq!(screen.take_messages(), []);
}

#[test]
fn a_folder_that_waits_does_not_keep_the_thing_from_its_list() {
    let mut screen = carry("tab", 50.0, 80.0);
    assert!(quad_filled(screen.scene(), RED).is_some());
    screen.release_button(PointerButton::Primary);
    assert_eq!(screen.take_messages(), [Msg::Dropped]);
}
