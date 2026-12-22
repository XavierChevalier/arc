use crate::support::{BLUE, GREEN, RED, assert_rect, quads, swatch};
use solstice_ui::prelude::*;
use solstice_ui::scene::{Command, Fill};
use solstice_ui::testing::{Harness, button, key};

fn fills(screen: &Harness<(), ()>) -> Vec<Fill> {
    let quads = quads(screen.scene());
    quads.into_iter().map(|quad| quad.fill.clone()).collect()
}

#[test]
fn a_higher_layer_is_painted_last_whatever_its_place_in_the_view() {
    let screen = Harness::of(|| {
        column()
            .child(swatch(RED).height(10.0).layer(2))
            .child(swatch(GREEN).height(10.0).layer(1))
            .child(swatch(BLUE).height(10.0))
    });
    assert_eq!(fills(&screen), [BLUE.into(), GREEN.into(), RED.into()]);
}

#[test]
fn layers_nest() {
    let screen = Harness::of(|| {
        column()
            .child(
                swatch(RED)
                    .height(30.0)
                    .layer(10)
                    .child(swatch(GREEN).height(10.0).width(5.0).layer(1)),
            )
            .child(swatch(BLUE).height(10.0).layer(5))
    });
    assert_eq!(fills(&screen), [BLUE.into(), RED.into(), GREEN.into()]);
}

#[test]
fn a_floating_element_escapes_the_clip_of_its_ancestors() {
    let screen = Harness::<_, ()>::of(|| {
        column().child(
            row().square(20.0).clip().child(
                swatch(RED)
                    .key("menu")
                    .absolute()
                    .top(30.0)
                    .square(50.0)
                    .layer(1),
            ),
        )
    });
    assert_eq!(fills(&screen), [RED.into()]);
    let clips = screen.scene().commands.iter();
    let mut clips = clips.filter(|command| matches!(command, Command::Push(l) if l.clip.is_some()));
    assert!(clips.next().is_none());
}

#[test]
fn a_floating_element_moves_and_fades_with_its_ancestors() {
    let screen = Harness::<_, ()>::of(|| {
        column().child(
            row()
                .square(20.0)
                .offset(100.0, 0.0)
                .opacity(0.5)
                .child(swatch(RED).key("menu").square(10.0).layer(1)),
        )
    });
    let pushed = screen
        .scene()
        .commands
        .iter()
        .find_map(|command| match command {
            Command::Push(layer) => Some(*layer),
            _ => None,
        });
    let layer = pushed.unwrap();
    assert!((layer.opacity - 0.5).abs() < f32::EPSILON);
    assert!((layer.offset[0] - 100.0).abs() < f32::EPSILON);
    assert_rect(screen.bounds(key("menu")), 100.0, 5.0, 10.0, 10.0);
}

#[test]
fn a_menu_hangs_from_its_button_and_takes_the_width_of_its_content() {
    let screen = Harness::<_, ()>::of(|| {
        row().align(Align::Start).padding(20.0).child(
            row().key("button").square(30.0).child(
                column()
                    .key("menu")
                    .anchored(Side::Below, Align::Start, 4.0)
                    .child(row().size(180.0, 90.0)),
            ),
        )
    });
    assert_rect(screen.bounds(key("menu")), 20.0, 54.0, 180.0, 90.0);
}

#[test]
fn a_menu_opened_near_the_corner_stays_in_the_window() {
    let corner = Rect::new(790.0, 590.0, 0.0, 0.0);
    let screen = Harness::<_, ()>::of(move || {
        column().child(
            row()
                .key("menu")
                .anchored_to(corner, Side::Below, Align::Start, 0.0)
                .size(200.0, 150.0),
        )
    });
    let menu = screen.bounds(key("menu"));
    assert!(menu.right() <= 800.0 && menu.bottom() <= 600.0, "{menu:?}");
}

#[test]
fn the_pointer_touches_the_highest_layer_first() {
    let mut screen = Harness::of(|| {
        column()
            .child(row().label("Above").inset(0.0).layer(1).on_click("above"))
            .child(row().label("Below").height(50.0).on_click("below"))
    });
    screen.click_at(10.0, 10.0);
    assert_eq!(screen.messages(), ["above"]);
    assert!(screen.exists(button("Below")));
}
