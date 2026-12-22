//! Looks of rectangles, borders, gradients, shadows and strokes.

mod support;

use solstice_testkit::golden::assert_golden;
use solstice_ui::scene::{Color, Command, Corners, Layer, Rect, Shadow, Stroke};
use support::*;

#[test]
fn corners_are_round_and_smooth_whatever_their_radii() {
    let mut studio = Studio::new();
    let radii = [
        Corners::default(),
        Corners::all(4.0),
        Corners::all(12.0),
        Corners::all(100.0),
        Corners([20.0, 0.0, 20.0, 0.0]),
        Corners([40.0, 8.0, 0.0, 16.0]),
    ];
    let mut commands = vec![ground(Color::hex(FROST))];
    for (index, corners) in (0_u8..).zip(radii) {
        let (column, row) = (f32::from(index % 3), f32::from(index / 3));
        let rect = Rect::new(10.0 + column * 80.0, 10.0 + row * 70.0, 70.0, 60.0);
        commands.push(Command::Quad(solstice_ui::scene::Quad {
            corners,
            ..block(rect, Color::hex(INK))
        }));
    }
    assert_golden("corners", &studio.draw(&scene(commands), [250, 150], 1.0));
}

#[test]
fn borders_follow_the_corner_inside_the_edge() {
    let mut studio = Studio::new();
    let mut commands = vec![ground(Color::hex(INK))];
    let cases = [
        (1.0, 9.0, Color::hex(EMBER)),
        (3.0, 9.0, Color::hex(EMBER)),
        (1.0, 30.0, Color::WHITE.alpha(0.3)),
        (6.0, 4.0, Color::WHITE.alpha(0.5)),
        (0.5, 9.0, Color::WHITE),
        (2.0, 0.0, Color::hex(DAWN)),
    ];
    for (index, (width, radius, color)) in (0_u8..).zip(cases) {
        let (column, row) = (f32::from(index % 3), f32::from(index / 3));
        let rect = Rect::new(10.0 + column * 80.0, 10.0 + row * 70.0, 70.0, 60.0);
        commands.push(Command::Quad(solstice_ui::scene::Quad {
            corners: Corners::all(radius),
            border: border(width, color),
            ..block(rect, Color::hex(DUSK).alpha(0.6))
        }));
    }
    assert_golden("borders", &studio.draw(&scene(commands), [250, 150], 1.0));
}

#[test]
fn gradients_blend_evenly_in_any_direction() {
    let mut studio = Studio::new();
    let [dusk, ember, dawn, ink] = [DUSK, EMBER, DAWN, INK].map(Color::hex);
    let fills = [
        linear(90.0, &[dusk, dawn]),
        linear(180.0, &[ink, dusk, ember, dawn]),
        linear(135.0, &[Color::hex(TIDE), dusk]),
        linear(90.0, &[ember, ember.alpha(0.0)]),
    ];
    let mut commands = vec![ground(Color::hex(FROST))];
    for (index, fill) in (0_u8..).zip(fills) {
        let (column, row) = (f32::from(index % 2), f32::from(index / 2));
        let rect = Rect::new(10.0 + column * 160.0, 10.0 + row * 90.0, 150.0, 80.0);
        commands.push(Command::Quad(solstice_ui::scene::Quad {
            corners: Corners::all(12.0),
            ..block(rect, fill)
        }));
    }
    assert_golden("gradients", &studio.draw(&scene(commands), [330, 190], 1.0));
}

#[test]
fn a_long_dark_gradient_shows_no_band() {
    let mut studio = Studio::new();
    // About seven steps of an 8-bit channel over 400 pixels: undithered, seven visible stripes.
    let fill = linear(90.0, &[Color::hex(0x16_172b), Color::hex(0x1d_1e32)]);
    let quad = Command::Quad(block(Rect::new(0.0, 0.0, 400.0, 64.0), fill));
    let image = studio.draw(&scene(vec![quad]), [400, 64], 1.0);
    let mean = |from: u32| {
        let block = (from..from + 8).flat_map(|x| (0..64).map(move |y| (x, y)));
        let sum: u32 = block
            .map(|(x, y)| u32::from(image.get_pixel(x, y)[0]))
            .sum();
        f64::from(sum) / 512.0
    };
    let means: Vec<f64> = (0..50).map(|column| mean(column * 8)).collect();
    for pair in means.windows(2) {
        let rise = pair[1] - pair[0];
        assert!((0.0..0.35).contains(&rise), "a step of {rise}");
    }
}

#[test]
fn flat_colours_are_exact() {
    let mut studio = Studio::new();
    let image = studio.draw(&scene(vec![ground(Color::hex(EMBER))]), [16, 16], 1.0);
    assert!(
        image
            .pixels()
            .all(|pixel| pixel.0 == [0xff, 0x8a, 0x5c, 255])
    );
}

#[test]
fn shadows_are_soft_and_stop_at_the_shape() {
    let mut studio = Studio::new();
    let ink = Color::hex(INK);
    let card = |x: f32, y: f32| Rect::new(x, y, 90.0, 60.0);
    let quads = [
        solstice_ui::scene::Quad {
            corners: Corners::all(12.0),
            shadow: shadow(24.0, 8.0, ink.alpha(0.35)),
            ..block(card(30.0, 30.0), Color::WHITE)
        },
        solstice_ui::scene::Quad {
            corners: Corners::all(30.0),
            shadow: shadow(4.0, 1.0, ink.alpha(0.6)),
            ..block(card(170.0, 30.0), Color::WHITE)
        },
        // See-through: the shadow must not darken it.
        solstice_ui::scene::Quad {
            corners: Corners([0.0, 24.0, 0.0, 24.0]),
            shadow: shadow(20.0, 0.0, ink.alpha(0.5)),
            ..block(card(30.0, 140.0), Color::WHITE.alpha(0.4))
        },
        solstice_ui::scene::Quad {
            corners: Corners::all(12.0),
            shadow: Some(Shadow {
                color: Color::hex(EMBER),
                blur: 0.0,
                spread: 4.0,
                offset: [6.0, 6.0],
            }),
            ..block(card(170.0, 140.0), Color::WHITE)
        },
    ];
    let mut commands = vec![ground(Color::hex(FROST))];
    commands.extend(quads.map(Command::Quad));
    assert_golden("shadows", &studio.draw(&scene(commands), [290, 230], 1.0));
}

#[test]
fn edges_stay_one_pixel_soft_when_a_layer_is_scaled() {
    let mut studio = Studio::new();
    let layer = |scale: f32, offset: [f32; 2]| Layer {
        scale,
        origin: [10.0, 10.0],
        offset,
        ..Layer::default()
    };
    let mut picture = scene(vec![ground(Color::hex(FROST))]);
    for (scale, offset) in [(0.5, [0.0, 0.0]), (1.37, [30.3, 0.4]), (3.0, [90.0, 0.0])] {
        picture.layer(layer(scale, offset), |inner| {
            inner.push(Command::Quad(solstice_ui::scene::Quad {
                corners: Corners::all(8.0),
                border: border(1.0, Color::hex(DUSK)),
                shadow: shadow(6.0, 2.0, Color::BLACK.alpha(0.3)),
                ..block(Rect::new(10.0, 10.0, 36.0, 30.0), Color::WHITE)
            }));
            inner.push(icon(
                "star",
                Rect::new(18.0, 15.0, 20.0, 20.0),
                Color::hex(EMBER),
            ));
        });
    }
    assert_golden("scaled-layers", &studio.draw(&picture, [230, 120], 1.0));
}

#[test]
fn strokes_have_round_ends_and_an_even_tint_where_they_cross() {
    let mut studio = Studio::new();
    let spiral: Vec<[f32; 2]> = (0_u16..240)
        .map(|step| {
            let turn = f32::from(step) * 0.08;
            let radius = 6.0 + turn * 2.6;
            [60.0 + radius * turn.cos(), 60.0 + radius * turn.sin()]
        })
        .collect();
    let stroke = |points: Vec<[f32; 2]>, width: f32, color: Color| {
        Command::Stroke(Stroke {
            points: points.into(),
            width,
            color,
        })
    };
    let zigzag = vec![
        [140.0, 20.0],
        [200.0, 100.0],
        [230.0, 20.0],
        [150.0, 70.0],
        [250.0, 95.0],
    ];
    let commands = vec![
        ground(Color::hex(FROST)),
        stroke(spiral, 3.0, Color::hex(DUSK)),
        stroke(zigzag, 14.0, Color::hex(EMBER).alpha(0.5)),
        stroke(vec![[270.0, 20.0]], 16.0, Color::hex(INK)),
        stroke(vec![[270.0, 50.0], [270.0, 100.0]], 1.0, Color::hex(INK)),
        stroke(vec![[280.0, 50.0], [290.0, 100.0]], 0.5, Color::hex(INK)),
    ];
    assert_golden("strokes", &studio.draw(&scene(commands), [300, 120], 1.0));
}
