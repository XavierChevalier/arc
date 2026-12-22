//! Two fingers going sideways over a list that scrolls up and down.

use solstice_ui::Input;
use solstice_ui::prelude::*;
use solstice_ui::testing::{Harness, key};

#[derive(Clone, Debug, PartialEq)]
enum Msg {
    Swipe(Swipe),
    Wheel,
}

fn view(shown: &bool) -> Element<Msg> {
    let lines = (0..40).map(|line| row().key(("line", line)).height(30.0).shrink(0.0));
    let list = column()
        .key("list")
        .size(200.0, 300.0)
        .scroll_y()
        .children(lines);
    column().when(*shown, |page| {
        page.child(
            column()
                .key("panel")
                .on_swipe(Msg::Swipe)
                .on_wheel(|_| Msg::Wheel)
                .child(list),
        )
    })
}

fn screen() -> Harness<bool, Msg> {
    Harness::new(true, view).size(400.0, 400.0)
}

#[test]
fn a_swipe_follows_the_fingers_and_ends_when_they_stop() {
    let mut screen = screen();
    screen.swipe(key("list"), -30.0, 0.0);
    assert_eq!(screen.take_messages(), [Msg::Swipe(Swipe::Moved(30.0))]);
    screen.advance(200.0);
    assert_eq!(screen.take_messages(), [Msg::Swipe(Swipe::Ended(0.0))]);
}

#[test]
fn the_end_tells_how_fast_the_fingers_were() {
    let mut screen = screen();
    for _ in 0..5 {
        screen.swipe(key("list"), -8.0, 0.0);
        screen.advance(10.0);
    }
    screen.advance(200.0);
    let last = screen.take_messages().pop();
    let Some(Msg::Swipe(Swipe::Ended(speed))) = last else {
        panic!("{last:?} is not the end of a swipe");
    };
    assert!((speed - 800.0).abs() < 1.0, "{speed}");
}

#[test]
fn a_swipe_ends_as_soon_as_the_fingers_are_known_to_be_lifted() {
    let mut screen = screen();
    for _ in 0..4 {
        screen.swipe(key("list"), -8.0, 0.0);
        screen.advance(10.0);
    }
    screen.take_messages();
    screen.input(Input::FingersResting(false));
    assert_eq!(screen.take_messages(), [Msg::Swipe(Swipe::Ended(800.0))]);
}

#[test]
fn the_momentum_of_a_swipe_does_not_begin_another() {
    let mut screen = screen();
    screen.swipe(key("list"), -30.0, 0.0);
    screen.input(Input::FingersResting(false));
    screen.take_messages();
    for _ in 0..20 {
        screen.advance(16.0);
        screen.swipe(key("list"), -9.0, 0.0);
    }
    assert_eq!(screen.take_messages(), []);
    // The system tells when the momentum is over: fingers may be back at once.
    screen.input(Input::FingersResting(false));
    screen.swipe(key("list"), -9.0, 0.0);
    assert_eq!(screen.take_messages(), [Msg::Swipe(Swipe::Moved(9.0))]);
}

#[test]
fn a_swipe_that_slips_down_a_little_does_not_scroll_the_list() {
    let mut screen = screen();
    screen.swipe(key("list"), -30.0, 0.0);
    screen.swipe(key("list"), -2.0, -9.0);
    let expected = [30.0, 2.0].map(|by| Msg::Swipe(Swipe::Moved(by)));
    assert_eq!(screen.take_messages(), expected);
}

#[test]
fn a_list_being_scrolled_does_not_swipe() {
    let mut screen = screen();
    screen.swipe(key("list"), 0.0, -40.0);
    screen.swipe(key("list"), -9.0, -4.0);
    let messages = screen.take_messages();
    assert!(
        !messages.iter().any(|m| matches!(m, Msg::Swipe(_))),
        "{messages:?}"
    );
}

#[test]
fn the_end_is_told_even_if_the_element_is_gone() {
    let mut screen = screen();
    screen.swipe(key("list"), -30.0, 0.0);
    screen.take_messages();
    screen.set(|shown| *shown = false);
    assert_eq!(screen.take_messages(), [Msg::Swipe(Swipe::Ended(0.0))]);
}

#[test]
fn a_swipe_ends_as_soon_as_the_fingers_are_known_to_leave() {
    let mut screen = screen();
    screen.input(Input::FingersResting(true));
    screen.swipe(key("list"), -30.0, 0.0);
    screen.take_messages();
    screen.input(Input::FingersResting(false));
    assert_eq!(screen.take_messages(), [Msg::Swipe(Swipe::Ended(0.0))]);
}

#[test]
fn what_the_system_prolongs_after_a_swipe_moves_nothing() {
    let mut screen = screen();
    screen.swipe(key("list"), -30.0, 0.0);
    screen.input(Input::FingersResting(false));
    screen.take_messages();
    for _ in 0..20 {
        screen.advance(16.0);
        screen.swipe(key("list"), -12.0, -3.0);
    }
    screen.advance(200.0);
    assert_eq!(screen.take_messages(), []);
    // Fingers that come back start another one, even at once.
    screen.input(Input::FingersResting(false));
    screen.input(Input::FingersResting(true));
    screen.swipe(key("list"), -30.0, 0.0);
    assert_eq!(screen.take_messages(), [Msg::Swipe(Swipe::Moved(30.0))]);
}

#[test]
fn fingers_that_come_back_during_the_impetus_swipe_again() {
    let mut screen = screen();
    screen.swipe(key("list"), -30.0, 0.0);
    screen.input(Input::FingersResting(false));
    screen.swipe(key("list"), -12.0, 0.0);
    screen.take_messages();
    screen.input(Input::FingersResting(true));
    screen.swipe(key("list"), -30.0, 0.0);
    assert_eq!(screen.take_messages(), [Msg::Swipe(Swipe::Moved(30.0))]);
}
