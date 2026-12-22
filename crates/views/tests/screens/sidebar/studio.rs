//! Pictures of a part of the window: what is around may change without breaking them.

use crate::support::{Screen, crop, draw, screen_with};
use solstice_domain::geometry::Rect;
use solstice_testkit::browser::{Browser, WINDOW};
use solstice_testkit::golden::assert_golden;
use solstice_ui::Fonts;
use solstice_ui::testing::Query;

/// Compares a part of the window with its reference, once `act` has put it in the right state.
/// `part` says what to frame, with a little of what is around.
pub(crate) fn assert_part(
    name: &str,
    browser: Browser,
    act: impl FnOnce(&mut Screen),
    part: impl FnOnce(&Screen) -> Rect,
) {
    let fonts = Fonts::embedded();
    let pages = browser.engine().open_pages();
    let mut screen = screen_with(fonts.clone(), browser);
    // What moves without end would never come to rest.
    screen.ui().set_reduced_motion(true);
    act(&mut screen);
    screen.settle();
    let picture = draw(&screen, &fonts, &pages, 1.0);
    let picture = crop(&picture, part(&screen), 1.0);
    assert_golden(&format!("screens/{name}"), &picture);
}

/// The element, and enough around to see its shadow.
pub(crate) fn around(part: impl Into<Query>) -> impl FnOnce(&Screen) -> Rect {
    let part = part.into();
    move |screen| {
        const MARGIN: f32 = 8.0;
        let bounds = screen.bounds(part);
        let (left, top) = ((bounds.x - MARGIN).max(0.0), (bounds.y - MARGIN).max(0.0));
        let right = (bounds.right() + MARGIN).min(WINDOW.width);
        let bottom = (bounds.bottom() + MARGIN).min(WINDOW.height);
        Rect::new(left, top, right - left, bottom - top)
    }
}
