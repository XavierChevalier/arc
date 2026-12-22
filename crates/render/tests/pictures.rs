//! Pages and images: upload, damage, reduction, rounding.

mod support;

use image::RgbaImage;
use solstice_render::{PictureError, PixelRect, Pixels};
use solstice_testkit::golden::assert_golden;
use solstice_ui::scene::{Color, Command, Corners, Picture, Rect, TextureId};
use support::*;

const PAGE: TextureId = TextureId::Page(1);

fn show(texture: TextureId, rect: Rect) -> Picture {
    Picture {
        texture,
        rect,
        source: Rect::UNIT,
        corners: Corners::default(),
        opacity: 1.0,
    }
}

/// Fine black and white columns above a colour chart: hard to reduce without artefacts.
fn chart(width: u32, height: u32) -> RgbaImage {
    RgbaImage::from_fn(width, height, |x, y| {
        let share = |part: u32, whole: u32| (part * 255 / whole) as u8;
        if y < height / 3 {
            let on = (x / 2) % 2 == 0;
            image::Rgba([if on { 255 } else { 0 }; 4].map(|c| c.max(1)))
        } else {
            image::Rgba([share(x, width), share(y, height), 120, 255])
        }
    })
}

fn opaque(mut picture: RgbaImage) -> RgbaImage {
    picture.pixels_mut().for_each(|pixel| pixel[3] = 255);
    picture
}

#[test]
fn a_page_at_its_size_is_copied_to_the_byte() {
    let mut studio = Studio::new();
    let page = opaque(chart(120, 90));
    let bgra: Vec<u8> = page
        .pixels()
        .flat_map(|p| [p[2], p[1], p[0], p[3]])
        .collect();
    let pixels = Pixels::from_page(&bgra, 120, 90);
    let pictures = studio.offscreen.renderer().pictures();
    pictures.update(PAGE, &pixels, &[]).unwrap();
    // A quarter of a pixel off, as fractional scales give: the page snaps to the grid.
    let picture = show(PAGE, Rect::new(4.25, 4.0, 119.6, 90.2));
    let image = studio.draw(&scene(vec![Command::Picture(picture)]), [130, 100], 1.0);
    for (x, y) in [(1, 1), (60, 10), (110, 80), (33, 45)] {
        assert_eq!(image.get_pixel(x + 4, y + 4), page.get_pixel(x, y));
    }
}

#[test]
fn beyond_its_end_a_picture_goes_on_with_its_last_pixels() {
    let mut studio = Studio::new();
    let page = RgbaImage::from_fn(32, 32, |x, _| match x {
        31 => image::Rgba([255, 0, 0, 255]),
        _ => image::Rgba([0, 255, 0, 255]),
    });
    let pixels = Pixels::from_image(page.as_raw(), 32, 32);
    let pictures = studio.offscreen.renderer().pictures();
    pictures.update(PAGE, &pixels, &[]).unwrap();
    let mut picture = show(PAGE, Rect::new(0.0, 0.0, 48.0, 40.0));
    picture.source = Rect::new(0.0, 0.0, 1.5, 1.25);
    let image = studio.draw(&scene(vec![Command::Picture(picture)]), [48, 40], 1.0);
    for (x, color) in [
        (10, [0, 255]),
        (30, [0, 255]),
        (31, [255, 0]),
        (47, [255, 0]),
    ] {
        for y in [0, 31, 39] {
            assert_eq!(image.get_pixel(x, y).0[..2], color, "{x}, {y}");
        }
    }
}

/// A window that is covered, or slow to get its turn, still receives what its page paints.
#[test]
fn a_page_painted_again_and_again_without_being_drawn_does_not_fill_the_memory() {
    const MIB: isize = 1 << 20;
    let mut studio = Studio::new();
    let gpu = studio.offscreen.gpu().clone();
    let page = vec![255; 512 * 512 * 4];
    let pixels = Pixels::from_page(&page, 512, 512);
    let staging = || {
        gpu.device()
            .get_internal_counters()
            .hal
            .buffer_memory
            .read()
    };
    let before = staging();
    for _ in 0..200 {
        let pictures = studio.offscreen.renderer().pictures();
        pictures.update(PAGE, &pixels, &[]).unwrap();
        gpu.device()
            .poll(wgpu::PollType::wait_indefinitely())
            .unwrap();
    }
    let held = (staging() - before) / MIB;
    assert!(held <= 8, "{held} MiB for a page of one");
}

#[test]
fn only_the_damaged_part_of_a_page_changes() {
    let mut studio = Studio::new();
    let before = vec![255; 32 * 32 * 4];
    let after: Vec<u8> = [0, 0, 255, 255].repeat(32 * 32);
    let pictures = studio.offscreen.renderer().pictures();
    let pixels = Pixels::from_page(&before, 32, 32);
    pictures.update(PAGE, &pixels, &[]).unwrap();
    let damage = PixelRect {
        x: 8,
        y: 4,
        width: 10,
        height: 6,
    };
    let pixels = Pixels::from_page(&after, 32, 32);
    pictures.update(PAGE, &pixels, &[damage]).unwrap();
    let whole = show(PAGE, Rect::new(0.0, 0.0, 32.0, 32.0));
    let image = studio.draw(&scene(vec![Command::Picture(whole)]), [32, 32], 1.0);
    let red = image
        .pixels()
        .filter(|pixel| pixel.0 == [255, 0, 0, 255])
        .count();
    assert_eq!(red, 60);
    assert_eq!(image.get_pixel(8, 4).0, [255, 0, 0, 255]);
    assert_eq!(image.get_pixel(18, 4).0, [255; 4]);
}

#[test]
fn painting_a_page_again_reuses_its_texture() {
    let mut studio = Studio::new();
    let data = vec![200; 64 * 64 * 4];
    let picture = scene(vec![Command::Picture(show(
        PAGE,
        Rect::new(0.0, 0.0, 64.0, 64.0),
    ))]);
    for _ in 0..3 {
        let pictures = studio.offscreen.renderer().pictures();
        let pixels = Pixels::from_page(&data, 64, 64);
        pictures.update(PAGE, &pixels, &[]).unwrap();
        studio.draw(&picture, [64, 64], 1.0);
    }
    assert_eq!(studio.offscreen.stats().created.textures, 0);
}

#[test]
fn truncated_pixels_are_refused_and_the_picture_kept() {
    let mut studio = Studio::new();
    let pictures = studio.offscreen.renderer().pictures();
    let data = vec![255; 16 * 16 * 4];
    let whole = Pixels::from_page(&data, 16, 16);
    pictures.update(PAGE, &whole, &[]).unwrap();
    let refusal = pictures.update(PAGE, &Pixels::from_page(&data, 32, 32), &[]);
    assert!(matches!(refusal, Err(PictureError::Truncated { .. })));
    assert_eq!(pictures.size(PAGE), Some([16, 16]));
}

#[test]
fn thumbnails_keep_the_light_of_fine_patterns() {
    let mut studio = Studio::new();
    let (width, height) = (512, 384);
    let chart = opaque(chart(width, height));
    let id = TextureId::Image(1);
    let pixels = Pixels::from_image(chart.as_raw(), width, height);
    let pictures = studio.offscreen.renderer().pictures();
    pictures.update(id, &pixels, &[]).unwrap();
    let mut commands = vec![ground(Color::hex(FROST))];
    let mut x = 10.0;
    for divisor in [2.3, 4.0, 9.0, 20.0] {
        let rect = Rect::new(x, 10.0, 512.0 / divisor, 384.0 / divisor);
        x += rect.width + 10.0;
        commands.push(Command::Picture(Picture {
            corners: Corners::all(8.0),
            ..show(id, rect)
        }));
    }
    let image = studio.draw(&scene(commands), [470, 190], 1.0);
    // Fine columns of black and white hold half the light, 188 once encoded. Averaging encoded
    // values would give 128; the hardware still does so inside a tap, hence the margin.
    for (x, y) in [(290, 30), (291, 30), (390, 20), (430, 13)] {
        let gray = image.get_pixel(x, y)[0];
        assert!(
            (150..=205).contains(&gray),
            "the columns became {gray} at {x}"
        );
    }
    assert_golden("thumbnails", &image);
}

#[test]
fn pictures_can_be_cropped_rounded_and_faded() {
    let mut studio = Studio::new();
    let picture = RgbaImage::from_fn(64, 64, |x, y| {
        let distance = (x as f32 - 31.5).hypot(y as f32 - 31.5);
        let alpha = ((30.0 - distance).clamp(0.0, 1.0) * 255.0) as u8;
        image::Rgba([(x * 4) as u8, (y * 4) as u8, 200, alpha])
    });
    let id = TextureId::Image(7);
    let pixels = Pixels::from_image(picture.as_raw(), 64, 64);
    let pictures = studio.offscreen.renderer().pictures();
    pictures.update(id, &pixels, &[]).unwrap();
    let commands = vec![
        ground(Color::hex(FROST)),
        Command::Picture(show(id, Rect::new(8.0, 8.0, 64.0, 64.0))),
        Command::Picture(show(id, Rect::new(80.0, 8.0, 100.0, 100.0))),
        Command::Picture(Picture {
            source: Rect::new(0.25, 0.25, 0.5, 0.5),
            corners: Corners::all(20.0),
            ..show(id, Rect::new(190.0, 8.0, 64.0, 64.0))
        }),
        Command::Picture(Picture {
            opacity: 0.4,
            ..show(id, Rect::new(262.0, 8.0, 64.0, 64.0))
        }),
    ];
    assert_golden("pictures", &studio.draw(&scene(commands), [334, 116], 1.0));
}

#[test]
fn a_removed_picture_is_no_longer_drawn() {
    let mut studio = Studio::new();
    let data = vec![255; 8 * 8 * 4];
    let pictures = studio.offscreen.renderer().pictures();
    let pixels = Pixels::from_page(&data, 8, 8);
    pictures.update(PAGE, &pixels, &[]).unwrap();
    pictures.remove(PAGE);
    assert!(!pictures.contains(PAGE));
    let picture = Command::Picture(show(PAGE, Rect::new(0.0, 0.0, 8.0, 8.0)));
    let image = studio.draw(&scene(vec![picture]), [8, 8], 1.0);
    assert!(image.pixels().all(|pixel| pixel.0 == [0; 4]));
}
