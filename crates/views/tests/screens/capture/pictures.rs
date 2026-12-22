//! Captures compared with reference pictures.

use super::{drag, on_a_page, release, selecting, taken};
use crate::library::{at_night, in_french};
use crate::support::{Screen, crop, draw, screen};
use solstice_application::features::capture::CaptureCommand;
use solstice_domain::geometry::{Rect, Size};
use solstice_domain::ids::TabId;
use solstice_testkit::browser::{Browser, WINDOW};
use solstice_testkit::golden::assert_golden;
use solstice_ui::Fonts;
use solstice_ui::scene::TextureId;
use solstice_ui::testing::Harness;
use solstice_views::{ImageKey, Images, Picture};

/// The part of the window where the page is.
fn drawn(screen: &mut Screen) -> image::RgbaImage {
    let browser = screen.state();
    let page = browser.state().layout(browser.window()).card;
    drawn_in(screen, page)
}

fn drawn_in(screen: &mut Screen, area: Rect) -> image::RgbaImage {
    screen.settle();
    let pages = screen.state().engine().open_pages();
    crop(&draw(screen, &Fonts::embedded(), &pages, 1.0), area, 1.0)
}

/// The middle of the window, without the sidebar.
const MIDDLE: Rect = Rect {
    x: 264.0,
    y: 8.0,
    width: WINDOW.width - 2.0 * 264.0,
    height: WINDOW.height - 16.0,
};

/// Pictures taken look like the page.
struct Taken(Size, TabId);

impl Images for Taken {
    fn picture(&self, key: &ImageKey) -> Option<Picture> {
        let is_taken = matches!(key, ImageKey::Capture(_));
        is_taken.then_some(Picture {
            texture: TextureId::Page(self.1.0),
            size: self.0,
        })
    }
}

fn with_picture(browser: Browser, size: Size) -> Screen {
    let page = browser.active_tab().unwrap();
    Harness::with_fonts(Fonts::embedded(), browser, move |browser: &Browser| {
        let (state, id) = (browser.state(), browser.window_id());
        solstice_views::window(state, id, &Taken(size, page), browser.now(), 0)
    })
    .size(WINDOW.width, WINDOW.height)
    .on_message(Browser::send)
}

#[test]
fn before_anything_is_drawn() {
    let picture = drawn(&mut screen(selecting()));
    assert_golden("screens/capture-start", &picture);
}

#[test]
fn an_area_at_night_in_french() {
    let mut browser = selecting();
    in_french(&mut browser);
    at_night(&mut browser);
    let mut screen = screen(browser);
    drag(&mut screen, (160.0, 120.0), (720.0, 460.0));
    release(&mut screen);
    assert_golden("screens/capture-area", &drawn(&mut screen));
}

#[test]
fn an_area_that_touches_the_top_while_it_is_drawn() {
    let mut screen = screen(selecting());
    drag(&mut screen, (300.0, 0.0), (640.0, 180.0));
    assert_golden("screens/capture-drawing", &drawn(&mut screen));
}

#[test]
fn a_picture_just_taken() {
    let mut screen = with_picture(taken(), Size::new(700.0, 480.0));
    assert_golden("screens/capture-taken", &drawn_in(&mut screen, MIDDLE));
}

#[test]
fn a_long_page_seen_at_a_readable_size() {
    let mut browser = taken();
    in_french(&mut browser);
    let mut screen = with_picture(browser, Size::new(1008.0, 6000.0));
    assert_golden("screens/capture-long", &drawn_in(&mut screen, MIDDLE));
}

#[test]
fn a_capture_on_its_way() {
    let mut browser = on_a_page();
    browser.arrange(|state| state.settings.reduce_motion = true);
    browser.send(CaptureCommand::TakeVisible);
    let mut screen = screen(browser);
    screen.ui().set_reduced_motion(true);
    assert_golden("screens/capture-waiting", &drawn(&mut screen));
}
