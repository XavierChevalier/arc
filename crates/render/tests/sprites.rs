//! Looks of text, emoji and icons.

mod support;

use cosmic_text::{CacheKey, CacheKeyFlags, Weight, fontdb};
use solstice_render::{GlyphContent, GlyphImage, GlyphSource, icon_names};
use solstice_testkit::golden::assert_golden;
use solstice_ui::scene::{Color, Command, Glyph, GlyphRun, Layer, Rect};
use support::*;

#[test]
fn text_is_crisp_on_light_and_on_dark() {
    let mut studio = Studio::new();
    let (ink, frost) = (Color::hex(INK), Color::hex(FROST));
    let mut commands = Vec::new();
    for (x, ground, color) in [(0.0, frost, ink), (220.0, ink, frost)] {
        commands.push(Command::Quad(block(
            Rect::new(x, 0.0, 220.0, 130.0),
            ground,
        )));
        let styles = [
            (Style::body(color), "The longest day, the shortest night"),
            (
                Style::body(color.alpha(0.6)),
                "Quiet hours — example.org/path",
            ),
            (
                Style {
                    size: 11.0,
                    weight: 600,
                    color,
                },
                "TODAY & Archive 0123456789",
            ),
            (
                Style {
                    size: 22.0,
                    weight: 500,
                    color: Color::hex(EMBER),
                },
                "Première lueur",
            ),
        ];
        let mut y = 8.0;
        for (style, text) in styles {
            commands.push(studio.line(text, [x + 12.0, y], style, 1.0));
            y += style.size * 1.4 + 8.0;
        }
    }
    assert_golden("text", &studio.draw(&scene(commands), [440, 130], 1.0));
}

#[test]
fn text_keeps_its_place_and_sharpness_at_other_scales() {
    let mut studio = Studio::new();
    let mut commands = vec![ground(Color::hex(FROST))];
    let style = Style::body(Color::hex(INK));
    commands.push(studio.line("Fractional scales stay sharp", [12.0, 8.0], style, 1.25));
    commands.push(icon(
        "search",
        Rect::new(12.0, 34.0, 16.0, 16.0),
        Color::hex(INK),
    ));
    let mut picture = scene(commands);
    let zoomed = Layer {
        scale: 2.0,
        offset: [36.0, 28.0],
        ..Layer::default()
    };
    let line = studio.line("Zoomed board", [0.0, 0.0], style, 1.25);
    picture.layer(zoomed, |inner| {
        inner.push(line);
        inner.push(icon(
            "note",
            Rect::new(84.0, 1.0, 16.0, 16.0),
            Color::hex(DUSK),
        ));
    });
    assert_golden("text-scales", &studio.draw(&picture, [340, 90], 1.25));
}

/// Draws a face, as a font of emoji would give it.
struct Faces;

impl GlyphSource for Faces {
    fn rasterise(&mut self, key: CacheKey) -> Option<GlyphImage> {
        let side = f32::from_bits(key.font_size_bits) as u32;
        let radius = side as f32 / 2.0;
        let mut data = Vec::new();
        for y in 0..side {
            for x in 0..side {
                let (x, y) = (x as f32 + 0.5 - radius, y as f32 + 0.5 - radius);
                let share = |distance: f32| (0.5 - distance).clamp(0.0, 1.0);
                let face = share(x.hypot(y) - radius);
                let eye = share((x.abs() - radius * 0.35).hypot(y + radius * 0.2) - radius * 0.13);
                let smile = share((x.hypot(y - radius * 0.1) - radius * 0.5).abs() - radius * 0.07);
                let dark = eye.max(if y > radius * 0.2 { smile } else { 0.0 });
                let rgb = [255.0, 194.0 - 160.0 * dark, 90.0 - 60.0 * dark];
                let red = 255.0 - 200.0 * dark;
                data.extend([red, rgb[1], rgb[2], 255.0].map(|c| (c * face).round() as u8));
            }
        }
        Some(GlyphImage {
            left: 0,
            top: side.cast_signed(),
            width: side,
            height: side,
            content: GlyphContent::Color,
            data,
        })
    }
}

#[test]
fn emoji_keep_their_colours_and_follow_the_opacity_of_the_text() {
    let mut studio = Studio::new();
    let face = |size: f32, x: i32, color: Color| {
        let (key, _, _) = CacheKey::new(
            fontdb::ID::dummy(),
            1,
            size,
            (0.0, 0.0),
            Weight::NORMAL,
            CacheKeyFlags::empty(),
        );
        let glyphs = [Glyph { key, x, y: 70 }].into();
        Command::Text(GlyphRun { glyphs, color })
    };
    let commands = vec![
        ground(Color::hex(FROST)),
        Command::Quad(block(Rect::new(110.0, 0.0, 110.0, 80.0), Color::hex(INK))),
        face(60.0, 10, Color::hex(DUSK)),
        face(20.0, 80, Color::hex(DUSK)),
        face(60.0, 120, Color::hex(DUSK).alpha(0.4)),
        face(20.0, 190, Color::WHITE),
    ];
    let image = draw_with(
        &mut studio.offscreen,
        &scene(commands),
        [220, 80],
        1.0,
        &mut Faces,
    );
    assert_golden("emoji", &image);
}

#[test]
fn the_icon_set_is_even_and_legible() {
    let mut studio = Studio::new();
    let names: Vec<&'static str> = icon_names().collect();
    let rows = names.len().div_ceil(14) as u32;
    let (width, height) = (14 * 28 + 8, rows * 28 + 8);
    let mut commands = vec![ground(Color::hex(FROST))];
    for (index, name) in names.into_iter().enumerate() {
        let (column, row) = ((index % 14) as f32, (index / 14) as f32);
        let rect = Rect::new(8.0 + column * 28.0, 8.0 + row * 28.0, 20.0, 20.0);
        commands.push(icon(name, rect, Color::hex(INK)));
    }
    let image = studio.draw(&scene(commands), [width * 2, height * 2], 2.0);
    assert_golden("icons", &image);
}

#[test]
fn small_icons_hold_on_a_dark_row() {
    let mut studio = Studio::new();
    let mut commands = vec![ground(Color::hex(INK))];
    let names = [
        "back",
        "forward",
        "reload",
        "lock",
        "star-filled",
        "sidebar",
        "settings",
    ];
    for (index, name) in (0_u8..).zip(names) {
        let rect = Rect::new(8.0 + f32::from(index) * 26.0, 8.0, 16.0, 16.0);
        commands.push(icon(name, rect, Color::hex(FROST)));
    }
    assert_golden(
        "icons-small",
        &studio.draw(&scene(commands), [192, 32], 1.0),
    );
}

#[test]
fn an_atlas_too_small_for_everything_still_draws_the_frame() {
    let mut studio = Studio::new();
    let icons: Vec<&'static str> = icon_names().collect();
    // Far more than the first atlas holds: it grows, then forgets what is no longer shown.
    for round in 0_u8..12 {
        let side = 180.0 + f32::from(round) * 4.0;
        let mut commands = vec![ground(Color::hex(FROST))];
        for name in &icons[..60] {
            commands.push(icon(name, Rect::new(4.0, 4.0, side, side), Color::hex(INK)));
        }
        studio.draw(&scene(commands), [256, 256], 1.0);
    }
    let last = vec![
        ground(Color::hex(FROST)),
        icon(
            "star-filled",
            Rect::new(0.0, 0.0, 64.0, 64.0),
            Color::hex(INK),
        ),
    ];
    let image = studio.draw(&scene(last), [64, 64], 1.0);
    assert_eq!(image.get_pixel(32, 32).0, [0x16, 0x17, 0x2b, 255]);
    assert_eq!(image.get_pixel(1, 1).0, [0xf4, 0xf5, 0xfa, 255]);
}
