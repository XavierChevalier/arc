use solstice_ui::prelude::*;
use solstice_ui::testing::Harness;
use solstice_ui::{Input, PointerButton};

#[derive(Clone, Debug, PartialEq)]
enum Msg {
    Clicked,
    Dragged(DragPhase, Point),
}

fn handle() -> Element<Msg> {
    row()
        .key("handle")
        .label("Handle")
        .size(100.0, 40.0)
        .on_click(Msg::Clicked)
        .on_drag(|drag| Msg::Dragged(drag.phase, drag.delta))
}

fn screen() -> Harness<(), Msg> {
    Harness::of(|| column().child(handle()))
}

fn phases(screen: &Harness<impl Sized, Msg>) -> Vec<DragPhase> {
    let messages = screen.messages().iter();
    let phases = messages.filter_map(|message| match message {
        Msg::Dragged(phase, _) => Some(*phase),
        Msg::Clicked => None,
    });
    phases.collect()
}

#[test]
fn a_drag_starts_moves_and_ends() {
    let mut screen = screen();
    screen.drag_by("Handle", 100.0, 0.0);
    let expected = [
        DragPhase::Start,
        DragPhase::Move,
        DragPhase::Move,
        DragPhase::Move,
        DragPhase::End,
    ];
    assert_eq!(phases(&screen), expected);
    assert!(!screen.messages().contains(&Msg::Clicked));
}

#[test]
fn the_steps_of_a_drag_add_up_to_the_whole_movement() {
    let mut screen = screen();
    screen.drag_by("Handle", 90.0, -30.0);
    let total = screen
        .messages()
        .iter()
        .fold(Point::default(), |sum, message| match message {
            Msg::Dragged(_, delta) => sum + *delta,
            Msg::Clicked => sum,
        });
    assert!(total.distance(Point::new(90.0, -30.0)) < 0.01, "{total:?}");
}

#[test]
fn a_trembling_hand_still_clicks() {
    let mut screen = screen();
    screen.drag_by("Handle", 2.0, 1.0);
    assert_eq!(screen.messages(), [Msg::Clicked]);
}

#[test]
fn escape_cancels_a_drag() {
    let mut screen = screen();
    screen.hover("Handle");
    screen.press_button(PointerButton::Primary);
    screen.move_pointer(200.0, 100.0);
    screen.press_key(Key::Escape);
    screen.release_button(PointerButton::Primary);
    assert_eq!(phases(&screen), [DragPhase::Start, DragPhase::Cancel]);
}

#[test]
fn a_drag_is_cancelled_when_the_window_loses_the_focus() {
    let mut screen = screen();
    screen.hover("Handle");
    screen.press_button(PointerButton::Primary);
    screen.move_pointer(200.0, 100.0);
    screen.input(Input::WindowFocused(false));
    assert_eq!(phases(&screen), [DragPhase::Start, DragPhase::Cancel]);
}

#[test]
fn a_drag_is_cancelled_when_its_element_disappears() {
    let mut screen = Harness::new(true, |shown: &bool| column().children(shown.then(handle)));
    screen.hover("Handle");
    screen.press_button(PointerButton::Primary);
    screen.move_pointer(200.0, 100.0);
    screen.set(|shown| *shown = false);
    assert_eq!(phases(&screen), [DragPhase::Start, DragPhase::Cancel]);
}

#[test]
fn a_drag_continues_out_of_the_window() {
    let mut screen = screen();
    screen.hover("Handle");
    screen.press_button(PointerButton::Primary);
    screen.move_pointer(200.0, 100.0);
    screen.leave();
    screen.move_pointer(-50.0, 100.0);
    screen.release_button(PointerButton::Primary);
    assert_eq!(
        phases(&screen),
        [DragPhase::Start, DragPhase::Move, DragPhase::End]
    );
}
