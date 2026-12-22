//! What is shown under something carried, and what is told when it is let go.

use crate::support::{BLUE, RED, quad_filled};
use solstice_ui::prelude::*;
use solstice_ui::testing::{Harness, key};
use solstice_ui::{PointerButton, Throw};

#[derive(Clone, Debug, PartialEq)]
enum Msg {
    Dropped,
    LetGo(Throw),
}

struct Ball;

/// A red ball of 40 by 40 above a zone of 400 by 300 that hints at its half under the pointer.
fn view(_: &()) -> Element<Msg> {
    let ball = row()
        .key("ball")
        .size(40.0, 40.0)
        .fill(RED)
        .draggable(Ball)
        .on_let_go(Msg::LetGo);
    let zone = row()
        .key("zone")
        .size(400.0, 300.0)
        .on_drop(|_: Carried<'_, Ball>| Msg::Dropped)
        .drop_hint(|ball: Carried<'_, Ball>| {
            let share = ball.spot.share();
            (share.y < 0.5).then(|| {
                let left = if share.x < 0.5 { 0.0 } else { 200.0 };
                let half = row().key("half").absolute().left(left).top(0.0);
                half.size(200.0, 300.0).fill(BLUE)
            })
        });
    column().align(Align::Start).child(ball).child(zone)
}

fn screen() -> Harness<(), Msg> {
    Harness::new((), view).size(600.0, 600.0)
}

fn pick_up(screen: &mut Harness<(), Msg>) {
    screen.hover(key("ball"));
    screen.press_button(PointerButton::Primary);
    screen.move_pointer(30.0, 20.0);
}

fn hint(screen: &Harness<(), Msg>) -> Option<Rect> {
    quad_filled(screen.scene(), BLUE).map(|quad| quad.rect)
}

#[test]
fn a_hint_shows_where_the_thing_would_go_and_follows_the_pointer() {
    let mut screen = screen();
    assert_eq!(hint(&screen), None);
    pick_up(&mut screen);
    screen.move_pointer(50.0, 100.0);
    assert_eq!(hint(&screen), Some(Rect::new(0.0, 40.0, 200.0, 300.0)));
    screen.move_pointer(350.0, 100.0);
    assert_eq!(hint(&screen), Some(Rect::new(200.0, 40.0, 200.0, 300.0)));
}

#[test]
fn no_hint_where_the_view_gives_none_nor_outside() {
    let mut screen = screen();
    pick_up(&mut screen);
    screen.move_pointer(50.0, 330.0);
    assert_eq!(hint(&screen), None);
    screen.move_pointer(50.0, 100.0);
    screen.move_pointer(500.0, 100.0);
    assert_eq!(hint(&screen), None);
}

#[test]
fn the_hint_does_not_stand_between_the_thing_and_its_target() {
    let mut screen = screen();
    pick_up(&mut screen);
    screen.move_pointer(50.0, 100.0);
    screen.move_pointer(52.0, 100.0);
    screen.release_button(PointerButton::Primary);
    assert_eq!(screen.messages(), [Msg::Dropped]);
    screen.settle();
    assert_eq!(hint(&screen), None);
}

#[test]
fn what_nobody_took_tells_where_it_was_let_go() {
    let mut screen = screen();
    pick_up(&mut screen);
    screen.move_pointer(520.0, 420.0);
    screen.advance(1_000.0);
    screen.release_button(PointerButton::Primary);
    let [Msg::LetGo(throw)] = screen.messages() else {
        panic!("{:?}", screen.messages());
    };
    assert_eq!(throw.bounds, Rect::new(500.0, 400.0, 40.0, 40.0));
    assert_eq!(throw.velocity, Point::default(), "it was held still");
}

#[test]
fn a_flick_gives_its_speed() {
    let mut screen = screen();
    pick_up(&mut screen);
    for step in 1_u8..=10 {
        screen.move_pointer(f32::from(step).mul_add(48.0, 30.0), 420.0);
        screen.advance(16.0);
    }
    screen.release_button(PointerButton::Primary);
    let Some(Msg::LetGo(throw)) = screen.messages().last() else {
        panic!("{:?}", screen.messages());
    };
    // 48 pixels every 16 milliseconds.
    assert!((1_500.0..3_500.0).contains(&throw.velocity.x), "{throw:?}");
}

#[test]
fn giving_up_is_not_letting_go() {
    let mut screen = screen();
    pick_up(&mut screen);
    screen.move_pointer(520.0, 420.0);
    screen.press_key(Key::Escape);
    assert_eq!(screen.messages(), []);
}
