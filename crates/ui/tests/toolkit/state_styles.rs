use crate::support::{BLUE, GREEN, RED, quad_filled};
use solstice_ui::prelude::*;
use solstice_ui::testing::{Harness, button};
use solstice_ui::{Input, PointerButton};

const YELLOW: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 0.0,
    a: 1.0,
};

fn painted<S>(screen: &Harness<S, ()>, color: Color) -> bool {
    quad_filled(screen.scene(), color).is_some()
}

fn styled_button() -> Element<()> {
    row()
        .label("Go")
        .size(80.0, 30.0)
        .fill(RED)
        .when_hovered(|s| s.fill(GREEN))
        .when_pressed(|s| s.fill(BLUE))
        .when_focus_visible(|s| s.fill(YELLOW))
        .on_click(())
}

#[test]
fn a_button_shows_that_it_is_hovered_then_pressed() {
    let mut screen = Harness::of(|| column().child(styled_button().align_self(Align::Start)));
    assert!(painted(&screen, RED));

    screen.hover(button("Go"));
    assert!(painted(&screen, GREEN));

    screen.press_button(PointerButton::Primary);
    assert!(painted(&screen, BLUE));

    screen.move_pointer(300.0, 300.0);
    assert!(
        painted(&screen, RED),
        "the pointer went away with the button held"
    );

    screen.move_pointer(10.0, 10.0);
    assert!(painted(&screen, BLUE), "it came back");

    screen.release_button(PointerButton::Primary);
    assert!(painted(&screen, GREEN));

    screen.leave();
    assert!(painted(&screen, RED));
}

#[test]
fn the_focus_ring_shows_for_the_keyboard_and_not_for_the_pointer() {
    let mut screen = Harness::of(|| column().child(styled_button().focusable()));
    screen.click(button("Go"));
    screen.leave();
    assert!(screen.is_focused(button("Go")));
    assert!(painted(&screen, RED));

    screen.press_key(Key::ArrowDown);
    assert!(painted(&screen, YELLOW));
}

#[test]
fn a_disabled_element_only_looks_disabled() {
    let mut screen = Harness::of(|| {
        column().child(
            styled_button()
                .disabled(true)
                .when_disabled(|s| s.fill(Color::WHITE)),
        )
    });
    screen.hover(button("Go"));
    assert!(painted(&screen, Color::WHITE));
    assert!(!painted(&screen, GREEN));
}

#[test]
fn a_selected_row_keeps_its_look_under_the_pointer() {
    let mut screen = Harness::of(|| {
        column().child(
            styled_button()
                .selected(true)
                .when_selected(|s| s.fill(Color::WHITE)),
        )
    });
    screen.hover(button("Go"));
    assert!(painted(&screen, Color::WHITE));
}

#[test]
fn a_close_button_shows_up_with_its_row() {
    let close = || {
        row()
            .square(10.0)
            .fill(RED)
            .opacity(0.0)
            .when_group_hovered(|s| s.opacity(1.0))
    };
    let mut screen = Harness::<_, ()>::of(move || {
        column()
            .child(row().hover_group().height(30.0).child(close()))
            .child(
                row()
                    .hover_group()
                    .height(30.0)
                    .child(row().child(text("x"))),
            )
    });
    assert!(!painted(&screen, RED));
    screen.move_pointer(100.0, 45.0);
    assert!(!painted(&screen, RED), "another row is hovered");
    screen.move_pointer(5.0, 15.0);
    assert!(painted(&screen, RED));
}

#[test]
fn the_colour_of_a_state_reaches_the_texts_inside() {
    let mut screen = Harness::of(|| {
        column().child(
            row()
                .color(RED)
                .when_hovered(|s| s.color(BLUE))
                .on_click(())
                .child(text("Label")),
        )
    });
    let color = |screen: &Harness<(), ()>| crate::support::runs(screen.scene())[0].color;
    assert_eq!(color(&screen), RED);
    screen.hover(button("Label"));
    assert_eq!(color(&screen), BLUE);
}

#[test]
fn a_state_may_change_the_layout() {
    let mut screen = Harness::<_, ()>::of(|| {
        column().child(
            row()
                .label("Grows")
                .height(20.0)
                .on_click(())
                .when_hovered(|s| s.height(40.0)),
        )
    });
    screen.hover(button("Grows"));
    assert!((screen.bounds(button("Grows")).height - 40.0).abs() < 0.01);
}

#[test]
fn moving_over_an_element_that_does_not_react_asks_for_nothing() {
    let mut screen = Harness::of(|| {
        column()
            .child(row().height(50.0).on_click(()).label("Still"))
            .child(
                row()
                    .height(50.0)
                    .label("Lively")
                    .on_click(())
                    .when_hovered(|s| s.fill(RED)),
            )
    });
    let moved = |screen: &mut Harness<(), ()>, y: f32| {
        let now = solstice_ui::Time::from_millis(2000.0);
        let input = Input::PointerMoved(Point::new(10.0, y));
        screen.ui().handle(input, now).needs_redraw()
    };
    assert!(!moved(&mut screen, 20.0));
    assert!(moved(&mut screen, 70.0));
    assert!(!moved(&mut screen, 75.0));
    assert!(moved(&mut screen, 20.0));
}

#[test]
fn what_shows_with_its_row_also_shows_to_the_keyboard() {
    let mut screen = Harness::of(|| {
        let close = row().label("Close").size(20.0, 20.0).fill(RED);
        let close = close.when_group_hovered(|s| s.fill(GREEN)).on_click(());
        column().child(row().hover_group().child(close))
    });
    assert!(painted(&screen, RED));
    screen.press_key(Key::Tab);
    assert!(painted(&screen, GREEN));
    screen.click_at(300.0, 300.0);
    assert!(painted(&screen, RED), "the pointer took over");
}
