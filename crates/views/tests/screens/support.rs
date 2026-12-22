//! A window without a screen: the views, the toolkit and the core, with a pretend engine.

#![expect(
    clippy::expect_used,
    reason = "a test that goes wrong should stop at once"
)]

use image::RgbaImage;
use solstice_application::Command;
use solstice_domain::geometry::Rect;
use solstice_domain::ids::TabId;
use solstice_render::{AdapterChoice, FontGlyphs, Offscreen, Pixels};
use solstice_testkit::browser::{Browser, WINDOW};
use solstice_ui::Fonts;
use solstice_ui::scene::TextureId;
use solstice_ui::testing::Harness;
use solstice_views::{ImageKey, Images, Picture};

/// Clicks and keys go through the toolkit, become commands, and reach the core at once.
pub(crate) type Screen = Harness<Browser, Command>;

pub(crate) fn screen(browser: Browser) -> Screen {
    screen_with(Fonts::embedded(), browser)
}

pub(crate) fn screen_with(fonts: Fonts, browser: Browser) -> Screen {
    screen_at(0, fonts, browser)
}

/// For somebody whose clocks show so many minutes more than the universal time.
pub(crate) fn screen_at(utc_offset_minutes: i32, fonts: Fonts, browser: Browser) -> Screen {
    Harness::with_fonts(fonts, browser, move |browser: &Browser| {
        solstice_views::window(
            browser.state(),
            browser.window_id(),
            &TestImages,
            browser.now(),
            utc_offset_minutes,
        )
    })
    .size(WINDOW.width, WINDOW.height)
    .on_message(Browser::send)
}

/// What a screen reader says of the keyboard: where it is, or what it goes through.
pub(crate) fn read_out(screen: &mut Screen) -> String {
    let described = screen.ui().accessibility_tree();
    let name_of = |id| {
        let mut nodes = described.nodes.iter();
        nodes.find(|(node, _)| *node == id).map(|(_, node)| node)
    };
    let focused = name_of(described.focus);
    let choice = focused.and_then(solstice_ui::accesskit::Node::active_descendant);
    let read = choice.and_then(name_of).or(focused);
    read.and_then(|node| node.label())
        .unwrap_or_default()
        .to_owned()
}

/// Draws the window at rest. Pages are plain sheets, each with its own tint.
pub(crate) fn picture(browser: Browser, scale: f32) -> RgbaImage {
    let fonts = Fonts::embedded();
    let pages = browser.engine().open_pages();
    let still = browser.state().reduced_motion();
    let mut screen = screen_with(fonts.clone(), browser).scale(scale);
    // What never stops turning cannot come to rest.
    screen.ui().set_reduced_motion(still);
    screen.settle();
    draw(&screen, &fonts, &pages, scale)
}

pub(crate) fn draw(screen: &Screen, fonts: &Fonts, pages: &[TabId], scale: f32) -> RgbaImage {
    let mut offscreen = Offscreen::new(AdapterChoice::Software)
        .or_else(|_| Offscreen::new(AdapterChoice::Hardware))
        .expect("a graphics adapter");
    for (index, tab) in pages.iter().enumerate() {
        let shade = 255 - 6 * u8::try_from(index % 8).unwrap_or_default();
        let sheet = [shade, shade, 255, 255].repeat(16);
        let pixels = Pixels::from_page(&sheet, 4, 4);
        offscreen
            .renderer()
            .pictures()
            .update(TextureId::Page(tab.0), &pixels, &[])
            .expect("a sheet");
    }
    let size = [WINDOW.width, WINDOW.height].map(|side| (side * scale) as u32);
    let image = fonts.with_font_system(|fonts| {
        let mut scaler = cosmic_text::SwashCache::new();
        let mut glyphs = FontGlyphs {
            fonts,
            scaler: &mut scaler,
        };
        offscreen.draw(screen.scene(), size, scale, &mut glyphs)
    });
    RgbaImage::from_raw(size[0], size[1], image.expect("a frame").data).expect("a whole image")
}

/// A part of a picture, in logical pixels: what is around may change without breaking the test.
pub(crate) fn crop(picture: &RgbaImage, area: Rect, scale: f32) -> RgbaImage {
    let [x, y, width, height] =
        [area.x, area.y, area.width, area.height].map(|value| (value * scale).round() as u32);
    image::imageops::crop_imm(picture, x, y, width, height).to_image()
}

struct TestImages;

impl Images for TestImages {
    fn picture(&self, _key: &ImageKey) -> Option<Picture> {
        None
    }
}
