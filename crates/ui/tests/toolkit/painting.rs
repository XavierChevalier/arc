use crate::support::{BLUE, GREEN, RED, assert_rect, quad_filled, quads, runs, swatch};
use solstice_ui::prelude::*;
use solstice_ui::scene::{Border, Command, Fill, Layer};
use solstice_ui::testing::{Harness, key};

fn paint(view: impl Fn() -> Element<()> + 'static) -> Vec<Command> {
    let screen = Harness::of(view).size(400.0, 300.0);
    screen.scene().commands.clone()
}

fn layers(commands: &[Command]) -> Vec<Layer> {
    let layers = commands.iter().filter_map(|command| match command {
        Command::Push(layer) => Some(*layer),
        _ => None,
    });
    layers.collect()
}

#[test]
fn a_parent_is_painted_before_its_children_and_siblings_in_order() {
    let commands = paint(|| {
        swatch(RED)
            .child(swatch(GREEN).square(10.0))
            .child(swatch(BLUE).square(10.0))
    });
    let fills: Vec<Fill> = commands
        .iter()
        .map(|command| match command {
            Command::Quad(quad) => quad.fill.clone(),
            other => panic!("unexpected {other:?}"),
        })
        .collect();
    assert_eq!(fills, [RED.into(), GREEN.into(), BLUE.into()]);
}

#[test]
fn an_element_without_a_look_paints_nothing() {
    assert!(paint(|| row().child(column().padding(10.0))).is_empty());
}

#[test]
fn glass_grain_and_content_are_painted_from_back_to_front() {
    let commands = paint(|| {
        row()
            .backdrop_blur(20.0)
            .fill(RED)
            .grain(0.1)
            .radius(12.0)
            .child(icon("star").color(BLUE))
    });
    let names: Vec<&str> = commands
        .iter()
        .map(|command| match command {
            Command::Backdrop { .. } => "backdrop",
            Command::Quad(_) => "quad",
            Command::Grain { .. } => "grain",
            Command::Icon(icon) => {
                assert_eq!((icon.name, icon.color), ("star", BLUE));
                "icon"
            }
            other => panic!("unexpected {other:?}"),
        })
        .collect();
    assert_eq!(names, ["backdrop", "quad", "grain", "icon"]);
}

#[test]
fn what_is_out_of_the_clip_is_not_painted() {
    let view = || {
        let rows = (0..100_u64).map(|id| {
            row()
                .key(("row", id))
                .height(20.0)
                .child(text(format!("Row {id}")))
        });
        column::<()>()
            .height(100.0)
            .clip()
            .children(rows.map(|row| row.shrink(0.0)))
    };
    let screen = Harness::of(view);
    assert_eq!(runs(screen.scene()).len(), 5);
    assert!(!screen.find(key(("row", 50))).visible);
}

#[test]
fn a_clip_follows_the_rounded_edge() {
    let commands = paint(|| {
        column().child(
            row()
                .square(100.0)
                .radius(12.0)
                .clip()
                .child(swatch(RED).size(200.0, 50.0).shrink(0.0)),
        )
    });
    let layers = layers(&commands);
    let (rect, corners) = layers[0].clip.unwrap();
    assert_rect(rect, 0.0, 0.0, 100.0, 100.0);
    assert_eq!(corners, Corners::all(12.0));
}

#[test]
fn a_border_is_not_covered_by_what_it_cuts() {
    let commands = paint(|| {
        swatch(RED)
            .border(1.0, BLUE)
            .clip()
            .child(swatch(GREEN).full())
    });
    let last = commands.last().unwrap();
    let Command::Quad(outline) = last else {
        panic!("{last:?} is not the border");
    };
    let border = Border {
        width: 1.0,
        color: BLUE,
    };
    assert_eq!(outline.border, Some(border));
    let Command::Quad(background) = &commands[0] else {
        panic!("no background");
    };
    assert_eq!(background.border, None);
}

#[test]
fn a_faded_group_is_flattened_once() {
    let commands = paint(|| swatch(RED).opacity(0.5).child(swatch(GREEN).square(10.0)));
    let layers = layers(&commands);
    assert_eq!(layers.len(), 1);
    assert!((layers[0].opacity - 0.5).abs() < f32::EPSILON);
}

#[test]
fn a_faded_text_needs_no_group() {
    let screen = Harness::<_, ()>::of(|| column().child(text("faded").color(RED).opacity(0.5)));
    assert!(layers(&screen.scene().commands).is_empty());
    assert!((runs(screen.scene())[0].color.a - 0.5).abs() < f32::EPSILON);
}

#[test]
fn an_invisible_element_costs_nothing() {
    assert!(paint(|| swatch(RED).opacity(0.0).child(text("ghost"))).is_empty());
}

#[test]
fn a_transform_moves_the_picture_and_not_the_layout() {
    let screen = Harness::<_, ()>::of(|| {
        column()
            .child(
                swatch(RED)
                    .key("card")
                    .size(100.0, 50.0)
                    .scale(0.5)
                    .offset(10.0, 0.0),
            )
            .child(swatch(BLUE).height(10.0).key("next"))
    });
    let quad = quad_filled(screen.scene(), RED).unwrap();
    assert_rect(quad.rect, 0.0, 0.0, 100.0, 50.0);
    let layer = layers(&screen.scene().commands)[0];
    assert_eq!((layer.origin, layer.offset), ([50.0, 25.0], [10.0, 0.0]));
    // Seen from the window, the card is smaller and shifted.
    assert_rect(screen.bounds(key("card")), 35.0, 12.5, 50.0, 25.0);
    assert_rect(screen.bounds(key("next")), 0.0, 50.0, 800.0, 10.0);
}

#[test]
fn an_element_shifted_into_view_is_painted() {
    let screen = Harness::<_, ()>::of(|| {
        column().child(
            swatch(RED)
                .absolute()
                .left(-200.0)
                .square(100.0)
                .offset(150.0, 0.0),
        )
    });
    assert!(quad_filled(screen.scene(), RED).is_some());
}

#[test]
fn a_shadow_is_seen_even_if_its_owner_is_not() {
    let shadow = Shadow {
        color: Color::BLACK,
        blur: 20.0,
        spread: 0.0,
        offset: [0.0, 0.0],
    };
    let screen = Harness::<_, ()>::of(move || {
        column().child(
            swatch(RED)
                .absolute()
                .left(-105.0)
                .square(100.0)
                .shadow(shadow),
        )
    });
    assert_eq!(quads(screen.scene()).len(), 1);
}

#[test]
fn a_picture_can_be_cropped_and_rounded() {
    let part = Rect::new(0.25, 0.0, 0.5, 1.0);
    let commands = paint(move || {
        column().child(
            picture(TextureId::Image(7))
                .square(16.0)
                .radius(4.0)
                .crop(part)
                .opacity(0.5),
        )
    });
    let [Command::Picture(picture)] = commands.as_slice() else {
        panic!("{commands:?}");
    };
    assert_eq!(
        (picture.texture, picture.source),
        (TextureId::Image(7), part)
    );
    assert_eq!(picture.corners, Corners::all(4.0));
    assert!((picture.opacity - 0.5).abs() < f32::EPSILON);
    assert_rect(picture.rect, 0.0, 0.0, 16.0, 16.0);
}

#[test]
fn free_drawing_receives_the_rectangle_of_the_layout() {
    let commands = paint(|| {
        column().padding(10.0).child(
            custom(|rect, scene| {
                scene.push(Command::Backdrop {
                    rect,
                    corners: Corners::default(),
                    radius: 1.0,
                });
            })
            .height(40.0),
        )
    });
    let [Command::Backdrop { rect, .. }] = commands.as_slice() else {
        panic!("{commands:?}");
    };
    assert_rect(*rect, 10.0, 10.0, 380.0, 40.0);
}

#[test]
fn gradients_keep_their_stops() {
    let sky = || linear_gradient(180.0, [(0.0, RED), (1.0, BLUE)]);
    let commands = paint(move || row().fill(sky()));
    let Command::Quad(quad) = &commands[0] else {
        panic!("{commands:?}");
    };
    assert_eq!(quad.fill, sky());
}
