use crate::support::RED;
use solstice_ui::prelude::*;
use solstice_ui::testing::{Harness, button, label, role};
use solstice_ui::{Input, PointerButton, Size};

#[derive(Clone, Debug, PartialEq)]
enum Msg {
    Click(&'static str),
    Double,
    Middle,
    Menu(Point, Size),
    Press,
    PressAt(Point),
    Outside,
    Enter(&'static str),
    Leave(&'static str),
    Wheel(Point, bool),
    With(Modifiers),
    Files(usize),
}

fn cell(name: &'static str) -> Element<Msg> {
    row().label(name).height(40.0).fill(RED)
}

#[test]
fn a_click_is_a_press_and_a_release_on_the_same_element() {
    let mut screen = Harness::of(|| {
        column()
            .child(cell("A").on_click(Msg::Click("a")))
            .child(cell("B").on_click(Msg::Click("b")))
    });
    screen.click("A");
    assert_eq!(screen.take_messages(), [Msg::Click("a")]);

    screen.hover("A");
    screen.press_button(PointerButton::Primary);
    screen.hover("B");
    screen.release_button(PointerButton::Primary);
    assert_eq!(screen.messages(), []);
}

#[test]
fn a_click_on_a_text_reaches_the_row_around_it() {
    let mut screen = Harness::of(|| {
        column().child(
            row()
                .on_click(Msg::Click("row"))
                .child(text("Title"))
                .child(
                    row()
                        .label("Close")
                        .square(10.0)
                        .on_click(Msg::Click("close")),
                ),
        )
    });
    screen.move_pointer(5.0, 5.0);
    screen.click_at(5.0, 5.0);
    screen.click(button("Close"));
    assert_eq!(screen.messages(), [Msg::Click("row"), Msg::Click("close")]);
}

#[test]
fn the_message_of_a_click_may_depend_on_the_modifiers() {
    let mut screen =
        Harness::of(|| column().child(cell("A").on_click_with(|c| Msg::With(c.modifiers))));
    screen.input(Input::ModifiersChanged(Modifiers::CONTROL));
    screen.click("A");
    assert_eq!(screen.messages(), [Msg::With(Modifiers::CONTROL)]);
}

#[test]
fn two_quick_clicks_are_a_double_click() {
    let mut screen = Harness::of(|| {
        column().child(
            cell("A")
                .on_click(Msg::Click("a"))
                .on_double_click(Msg::Double),
        )
    });
    screen.double_click("A");
    assert_eq!(screen.take_messages(), [Msg::Click("a"), Msg::Double]);

    screen.click("A");
    screen.advance(600.0);
    screen.click("A");
    assert_eq!(
        screen.take_messages(),
        [Msg::Click("a"), Msg::Click("a")],
        "too slow"
    );
}

#[test]
fn two_quick_clicks_are_two_clicks_without_a_double_click() {
    let mut screen = Harness::of(|| column().child(cell("A").on_click(Msg::Click("a"))));
    screen.double_click("A");
    assert_eq!(screen.messages(), [Msg::Click("a"), Msg::Click("a")]);
}

#[test]
fn clicks_on_neighbours_are_not_a_double_click() {
    let mut screen = Harness::new(false, |swapped: &bool| {
        let name = if *swapped { "B" } else { "A" };
        column().child(
            cell(name)
                .key(name)
                .on_click(Msg::Click(name))
                .on_double_click(Msg::Double),
        )
    })
    .on_message(|swapped, _| *swapped = true);
    screen.click("A");
    screen.click("B");
    assert_eq!(screen.messages(), [Msg::Click("A"), Msg::Click("B")]);
}

#[test]
fn each_button_has_its_message() {
    let mut screen = Harness::of(|| {
        column().child(
            cell("A")
                .on_press(Msg::Press)
                .on_middle_click(Msg::Middle)
                .on_secondary_click(|click| {
                    Msg::Menu(
                        click.position,
                        Size::new(click.bounds.width, click.bounds.height),
                    )
                }),
        )
    });
    screen.middle_click("A");
    assert_eq!(screen.take_messages(), [Msg::Middle]);
    screen.secondary_click("A");
    let menu = Msg::Menu(Point::new(400.0, 20.0), Size::new(800.0, 40.0));
    assert_eq!(screen.take_messages(), [menu]);
    screen.press_button(PointerButton::Primary);
    assert_eq!(screen.messages(), [Msg::Press]);
}

#[test]
fn a_press_says_where_before_the_button_is_released() {
    let mut screen = Harness::of(|| {
        column().child(cell("A").on_press_with(|press| Msg::PressAt(press.position)))
    });
    screen.move_pointer(30.0, 12.0);
    screen.press_button(PointerButton::Primary);
    assert_eq!(screen.messages(), [Msg::PressAt(Point::new(30.0, 12.0))]);
}

#[test]
fn a_disabled_button_does_nothing_and_neither_does_its_row() {
    let mut screen = Harness::of(|| {
        column().child(
            row().height(40.0).on_click(Msg::Click("row")).child(
                row()
                    .label("Off")
                    .square(20.0)
                    .disabled(true)
                    .on_click(Msg::Click("off")),
            ),
        )
    });
    screen.click(button("Off"));
    assert_eq!(screen.messages(), []);
}

#[test]
fn pressing_elsewhere_closes_a_menu() {
    let mut screen = Harness::of(|| {
        column()
            .child(
                cell("Menu").on_press_outside(Msg::Outside).child(
                    row()
                        .label("Item")
                        .square(20.0)
                        .on_click(Msg::Click("item")),
                ),
            )
            .child(cell("Other"))
    });
    screen.click(button("Item"));
    assert_eq!(screen.take_messages(), [Msg::Click("item")]);
    screen.click("Other");
    assert_eq!(screen.messages(), [Msg::Outside]);
}

#[test]
fn hover_messages_follow_the_pointer() {
    let mut screen = Harness::of(|| {
        column()
            .child(
                cell("A").on_hover(Msg::Enter("a"), Msg::Leave("a")).child(
                    cell("Inner")
                        .fill_space()
                        .on_hover(Msg::Enter("inner"), Msg::Leave("inner")),
                ),
            )
            .child(cell("B").on_hover(Msg::Enter("b"), Msg::Leave("b")))
    });
    screen.hover("Inner");
    assert_eq!(
        screen.take_messages(),
        [Msg::Enter("a"), Msg::Enter("inner")]
    );
    screen.hover("B");
    assert_eq!(
        screen.take_messages(),
        [Msg::Leave("inner"), Msg::Leave("a"), Msg::Enter("b")]
    );
    screen.leave();
    assert_eq!(screen.messages(), [Msg::Leave("b")]);
}

#[test]
fn an_element_that_vanishes_under_the_pointer_is_left() {
    let mut screen = Harness::new(true, |shown: &bool| {
        let row = cell("A")
            .key("a")
            .on_hover(Msg::Enter("a"), Msg::Leave("a"));
        column().children(shown.then_some(row))
    });
    screen.hover("A");
    screen.set(|shown| *shown = false);
    assert_eq!(screen.messages(), [Msg::Enter("a"), Msg::Leave("a")]);
}

#[test]
fn hover_is_updated_when_things_move_under_a_still_pointer() {
    let mut screen = Harness::new(0.0, |top: &f32| {
        column()
            .padding_top(*top)
            .child(cell("A").on_hover(Msg::Enter("a"), Msg::Leave("a")))
    });
    screen.move_pointer(10.0, 60.0);
    assert_eq!(screen.messages(), []);
    screen.set(|top| *top = 50.0);
    assert_eq!(screen.messages(), [Msg::Enter("a")]);
}

#[test]
fn the_wheel_goes_to_the_closest_element_that_listens() {
    let mut screen = Harness::of(|| {
        column()
            .on_wheel(|wheel| Msg::Wheel(wheel.delta, wheel.precise))
            .child(cell("Row"))
    });
    screen.wheel("Row", -1.0);
    screen.swipe("Row", 3.0, 0.0);
    assert_eq!(
        screen.messages(),
        [
            Msg::Wheel(Point::new(0.0, -40.0), false),
            Msg::Wheel(Point::new(3.0, 0.0), true)
        ]
    );
}

#[test]
fn files_can_be_dropped() {
    let mut screen = Harness::of(|| {
        column().child(cell("Board").on_files_dropped(|d| Msg::Files(d.paths.len())))
    });
    screen.drop_files("Board", ["a.png".into(), "b.png".into()]);
    assert_eq!(screen.messages(), [Msg::Files(2)]);
}

#[test]
fn a_transparent_container_does_not_stop_the_pointer() {
    let mut screen = Harness::of(|| {
        column()
            .child(cell("Below").on_click(Msg::Click("below")))
            .child(
                row()
                    .inset(0.0)
                    .layer(1)
                    .child(row().label("Box").square(10.0).fill(RED)),
            )
    });
    screen.click("Below");
    assert_eq!(screen.messages(), [Msg::Click("below")]);
}

#[test]
fn a_painted_panel_stops_the_pointer_unless_told_otherwise() {
    let view = |ignored: &bool| {
        let panel = row().inset(0.0).layer(1).fill(RED);
        let panel = panel.when(*ignored, Element::ignore_pointer);
        column()
            .child(cell("Below").on_click(Msg::Click("below")))
            .child(panel)
    };
    let mut screen = Harness::new(false, view);
    screen.click_at(10.0, 10.0);
    assert_eq!(screen.messages(), []);
    screen.set(|ignored| *ignored = true);
    screen.click_at(10.0, 10.0);
    assert_eq!(screen.messages(), [Msg::Click("below")]);
}

#[test]
fn round_buttons_are_round_for_the_pointer_too() {
    let mut screen = Harness::of(|| {
        column().child(
            row()
                .label("Pebble")
                .square(44.0)
                .radius(22.0)
                .on_click(Msg::Click("pebble")),
        )
    });
    screen.click_at(2.0, 2.0);
    assert_eq!(screen.messages(), []);
    screen.click("Pebble");
    assert_eq!(screen.messages(), [Msg::Click("pebble")]);
}

#[test]
fn what_is_cut_cannot_be_touched() {
    let mut screen = Harness::of(|| {
        column().child(
            row().square(50.0).align(Align::Start).clip().child(
                row()
                    .label("Wide")
                    .size(200.0, 50.0)
                    .shrink(0.0)
                    .on_click(Msg::Click("wide")),
            ),
        )
    });
    screen.click_at(80.0, 20.0);
    assert_eq!(screen.messages(), []);
    screen.click_at(20.0, 20.0);
    assert_eq!(screen.messages(), [Msg::Click("wide")]);
}

#[test]
fn a_scaled_element_is_touched_where_it_is_seen() {
    let mut screen = Harness::of(|| {
        column().child(
            row()
                .label("Card")
                .square(100.0)
                .scale(0.5)
                .on_click(Msg::Click("card")),
        )
    });
    screen.click_at(10.0, 10.0);
    assert_eq!(screen.messages(), []);
    screen.click_at(30.0, 30.0);
    assert_eq!(screen.messages(), [Msg::Click("card")]);
}

#[test]
fn the_cursor_comes_from_the_closest_element_that_has_one() {
    let mut screen = Harness::of(|| {
        column()
            .child(cell("Link").cursor(Cursor::Pointer).child(text("word")))
            .child(cell("Plain"))
    });
    screen.hover("Link");
    assert_eq!(screen.cursor(), Cursor::Pointer);
    screen.hover("Plain");
    assert_eq!(screen.cursor(), Cursor::Default);
}

#[test]
fn the_shell_knows_whether_an_input_was_used() {
    let mut screen = Harness::of(|| {
        column()
            .child(cell("Row").on_click(Msg::Click("row")))
            .child(row().role(Role::Group).height(50.0))
    });
    screen.hover("Row");
    assert!(screen.input(Input::PointerPressed(PointerButton::Primary)));
    assert!(screen.input(Input::PointerReleased(PointerButton::Primary)));
    assert!(!screen.input(Input::PointerPressed(PointerButton::Back)));
    screen.move_pointer(10.0, 500.0);
    assert!(!screen.input(Input::PointerPressed(PointerButton::Primary)));
    assert!(screen.exists(role(Role::Group)) && !screen.exists(label("Row")));
}

#[test]
fn an_element_that_comes_under_a_still_pointer_is_not_pointed_at() {
    let mut screen = Harness::new(false, |listed: &bool| {
        let rows = ["A", "B"].map(|name| cell(name).on_point(Msg::Enter(name)));
        column().when(*listed, |list| list.children(rows))
    });
    screen.move_pointer(5.0, 5.0);
    screen.set(|listed| *listed = true);
    assert_eq!(screen.messages(), []);
    screen.move_pointer(6.0, 5.0);
    assert_eq!(screen.take_messages(), [Msg::Enter("A")]);
    screen.move_pointer(6.0, 45.0);
    assert_eq!(screen.messages(), [Msg::Enter("B")]);
}
