//! Looks of clips, groups, frosted glass and grain.

mod support;

use image::RgbaImage;
use solstice_testkit::golden::assert_golden;
use solstice_ui::scene::{Color, Command, Corners, Layer, Quad, Rect, Scene};
use support::*;

/// Vivid stripes and discs, to see through things.
fn wallpaper() -> Vec<Command> {
    let mut commands = vec![Command::Quad(block(
        Rect::new(0.0, 0.0, 400.0, 300.0),
        linear(
            120.0,
            &[Color::hex(DUSK), Color::hex(EMBER), Color::hex(DAWN)],
        ),
    ))];
    for index in 0_u8..14 {
        let x = f32::from(index) * 24.0;
        let stripe = Rect::new(x, 0.0, 4.0, 300.0);
        commands.push(Command::Quad(block(stripe, Color::hex(FROST))));
    }
    commands
}

fn layer(opacity: f32) -> Layer {
    Layer {
        opacity,
        ..Layer::default()
    }
}

fn clip(rect: Rect, radius: f32) -> Layer {
    Layer {
        clip: Some((rect, Corners::all(radius))),
        ..Layer::default()
    }
}

fn glass(rect: Rect, radius: f32) -> Command {
    Command::Backdrop {
        rect,
        corners: Corners::all(14.0),
        radius,
    }
}

#[test]
fn nested_round_clips_cut_everything_cleanly() {
    let mut studio = Studio::new();
    let mut picture = scene(vec![ground(Color::hex(FROST))]);
    picture.layer(clip(Rect::new(10.0, 10.0, 140.0, 100.0), 30.0), |outer| {
        outer.push(Command::Quad(block(
            Rect::new(0.0, 0.0, 200.0, 200.0),
            Color::hex(INK),
        )));
        outer.layer(clip(Rect::new(60.0, 40.0, 140.0, 100.0), 24.0), |inner| {
            inner.push(Command::Quad(block(
                Rect::new(0.0, 0.0, 200.0, 200.0),
                Color::hex(EMBER),
            )));
            inner.push(icon(
                "globe",
                Rect::new(52.0, 32.0, 60.0, 60.0),
                Color::WHITE,
            ));
        });
    });
    assert_golden("nested-clips", &studio.draw(&picture, [160, 120], 1.0));
}

#[test]
fn a_child_filling_its_clip_leaves_no_fringe() {
    let mut studio = Studio::new();
    let card = Rect::new(8.0, 8.0, 80.0, 60.0);
    let plain = Command::Quad(Quad {
        corners: Corners::all(16.0),
        ..block(card, Color::hex(INK))
    });
    let mut direct = scene(vec![ground(Color::WHITE)]);
    direct.push(plain.clone());
    let mut clipped = scene(vec![ground(Color::WHITE)]);
    clipped.layer(clip(card, 16.0), |inner| inner.push(plain));
    let size = [96, 76];
    let direct = studio.draw(&direct, size, 1.0);
    assert_eq!(largest_gap(&direct, &studio.draw(&clipped, size, 1.0)), 0);
}

#[test]
fn a_fading_group_never_shows_what_it_hides() {
    let mut studio = Studio::new();
    let mut picture = Scene {
        commands: wallpaper(),
    };
    for (index, opacity) in (0_u8..).zip([1.0, 0.6, 0.2]) {
        let x = 16.0 + f32::from(index) * 104.0;
        picture.layer(layer(opacity), |group| {
            group.push(Command::Quad(Quad {
                corners: Corners::all(12.0),
                shadow: shadow(16.0, 6.0, Color::BLACK.alpha(0.5)),
                ..block(Rect::new(x, 20.0, 80.0, 80.0), Color::hex(INK))
            }));
            group.push(Command::Quad(Quad {
                corners: Corners::all(20.0),
                ..block(Rect::new(x + 20.0, 40.0, 40.0, 40.0), Color::hex(TIDE))
            }));
            group.push(icon(
                "moon",
                Rect::new(x + 30.0, 50.0, 20.0, 20.0),
                Color::WHITE,
            ));
        });
    }
    assert_golden("opacity-groups", &studio.draw(&picture, [320, 120], 1.0));
}

#[test]
fn a_group_at_half_opacity_is_halfway_between_with_and_without() {
    let mut studio = Studio::new();
    let content = [
        Command::Quad(block(Rect::new(10.0, 10.0, 60.0, 40.0), Color::hex(INK))),
        Command::Quad(block(Rect::new(30.0, 20.0, 60.0, 40.0), Color::hex(EMBER))),
    ];
    let with = |opacity: f32| {
        let mut picture = scene(vec![ground(Color::hex(FROST))]);
        picture.layer(layer(opacity), |group| {
            for command in &content {
                group.push(command.clone());
            }
        });
        picture
    };
    let size = [100, 70];
    let [none, half, full] = [0.0, 0.5, 1.0].map(|o| studio.draw(&with(o), size, 1.0));
    for ((none, half), full) in none.pixels().zip(half.pixels()).zip(full.pixels()) {
        for channel in 0..3 {
            let middle = none[channel].midpoint(full[channel]);
            assert!(middle.abs_diff(half[channel]) <= 2);
        }
    }
}

#[test]
fn frosted_glass_blurs_only_what_is_under_it() {
    let mut studio = Studio::new();
    let mut commands = wallpaper();
    commands.push(glass(Rect::new(20.0, 20.0, 120.0, 140.0), 8.0));
    commands.push(glass(Rect::new(170.0, 20.0, 130.0, 140.0), 40.0));
    commands.push(Command::Quad(Quad {
        corners: Corners::all(14.0),
        border: border(1.0, Color::WHITE.alpha(0.4)),
        ..block(
            Rect::new(170.0, 20.0, 130.0, 140.0),
            Color::hex(FROST).alpha(0.5),
        )
    }));
    assert_golden("backdrop", &studio.draw(&scene(commands), [320, 180], 1.0));
}

#[test]
fn a_blur_has_the_width_asked_for() {
    let mut studio = Studio::new();
    for radius in [2.0, 3.0, 4.4, 8.0, 14.0, 24.0, 40.0, 70.0] {
        // Halving pairs pixels up, so an edge spreads a little more or less depending on where it
        // falls: the width asked for is the average.
        let edges = 196_u8..204;
        let count = f64::from(edges.len() as u32);
        let variances = edges.map(|at| edge_variance(&blurred_edge(&mut studio, at, radius)));
        let measured = (variances.sum::<f64>() / count).sqrt();
        let wanted = f64::from(radius) / 2.0;
        assert!(
            (measured - wanted).abs() < 0.05 * wanted,
            "a radius of {radius} spreads over {measured} instead of {wanted}"
        );
    }
}

fn blurred_edge(studio: &mut Studio, at: u8, radius: f32) -> RgbaImage {
    let light = Rect::new(f32::from(at), 0.0, 400.0, 16.0);
    let commands = vec![
        ground(Color::BLACK),
        Command::Quad(block(light, Color::WHITE)),
        Command::Backdrop {
            rect: Rect::new(0.0, 0.0, 400.0, 16.0),
            corners: Corners::default(),
            radius,
        },
    ];
    studio.draw(&scene(commands), [400, 16], 1.0)
}

/// Variance of the blur that turned a sharp vertical edge into this one.
fn edge_variance(image: &RgbaImage) -> f64 {
    let light = |x: u32| {
        let encoded = f64::from(image.get_pixel(x, 8)[0]) / 255.0;
        ((encoded + 0.055) / 1.055).powf(2.4)
    };
    let slopes: Vec<(f64, f64)> = (1..400)
        .map(|x| (f64::from(x), light(x) - light(x - 1)))
        .collect();
    let total: f64 = slopes.iter().map(|(_, slope)| slope).sum();
    let mean = slopes.iter().map(|(x, slope)| x * slope).sum::<f64>() / total;
    let spread = |(x, slope): &(f64, f64)| (x - mean).powi(2) * slope;
    slopes.iter().map(spread).sum::<f64>() / total
}

#[test]
fn glass_in_a_fading_panel_does_not_pop() {
    let mut studio = Studio::new();
    let panel = |opacity: f32| {
        let mut picture = Scene {
            commands: wallpaper(),
        };
        let rect = Rect::new(20.0, 20.0, 120.0, 80.0);
        picture.layer(layer(opacity), |group| {
            group.push(glass(rect, 20.0));
            group.push(Command::Quad(Quad {
                corners: Corners::all(14.0),
                ..block(rect, Color::hex(INK).alpha(0.4))
            }));
        });
        picture
    };
    let size = [160, 120];
    let almost = studio.draw(&panel(0.99), size, 1.0);
    let full = studio.draw(&panel(1.0), size, 1.0);
    assert!(largest_gap(&almost, &full) <= 6);
}

#[test]
fn grain_is_fine_neutral_and_stable() {
    let mut studio = Studio::new();
    let grain = |x: f32, amount: f32| Command::Grain {
        rect: Rect::new(x, 10.0, 90.0, 90.0),
        corners: Corners::all(20.0),
        amount,
    };
    let sky = linear(160.0, &[Color::hex(DUSK), Color::hex(EMBER)]);
    let commands = vec![
        Command::Quad(block(Rect::new(0.0, 0.0, 330.0, 110.0), sky)),
        grain(10.0, 0.2),
        grain(120.0, 0.5),
        grain(230.0, 1.0),
    ];
    let picture = scene(commands);
    let first = studio.draw(&picture, [330, 110], 1.0);
    let second = studio.draw(&picture, [330, 110], 1.0);
    assert_eq!(first, second);
    assert_golden("grain", &first);
}

#[test]
fn grain_does_not_change_the_brightness() {
    let mut studio = Studio::new();
    let flat = Color::from_bytes(128, 128, 128);
    let commands = vec![
        ground(flat),
        Command::Grain {
            rect: Rect::new(0.0, 0.0, 128.0, 128.0),
            corners: Corners::default(),
            amount: 1.0,
        },
    ];
    let image = studio.draw(&scene(commands), [128, 128], 1.0);
    let sum: u32 = image.pixels().map(|pixel| u32::from(pixel[0])).sum();
    let mean = f64::from(sum) / (128.0 * 128.0);
    assert!((mean - 128.0).abs() < 1.5, "the mean is {mean}");
}

fn largest_gap(left: &RgbaImage, right: &RgbaImage) -> u8 {
    let channels = left.as_raw().iter().zip(right.as_raw());
    channels.map(|(a, b)| a.abs_diff(*b)).max().unwrap_or(0)
}
