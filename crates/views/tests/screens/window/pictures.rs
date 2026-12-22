//! What the frame looks like around a page.

use super::{hidden, on_the_right};
use crate::sidebar::furnished::with_sidebar;
use crate::sidebar::scenes::{in_french, lived_in};
use crate::sidebar::studio::assert_part;
use crate::support::Screen;
use solstice_domain::geometry::Rect;
use solstice_domain::shortcuts::Platform;
use solstice_testkit::browser::{Browser, WINDOW};

/// The upper part of the window is enough: the rest is seen in the pictures of the sidebar.
const HEIGHT: f32 = 240.0;

fn left(width: f32) -> impl FnOnce(&Screen) -> Rect {
    move |_| Rect::new(0.0, 0.0, width, HEIGHT)
}

fn assert_left(name: &str, browser: Browser) {
    assert_part(&format!("window-{name}"), browser, |_| {}, left(340.0));
}

#[test]
fn a_floating_sidebar_lies_over_the_card() {
    let browser = with_sidebar(lived_in("polar-glow"), |sidebar| {
        sidebar.docked = false;
        sidebar.peeking = true;
    });
    assert_left("floating", browser);
}

#[test]
fn a_hidden_sidebar_leaves_a_thin_margin_of_sky() {
    assert_left("alone", hidden(lived_in("last-ember")));
}

#[test]
fn a_window_of_macos_leaves_room_for_the_buttons_of_the_system() {
    let mut browser = in_french(lived_in("passing-cloud"));
    browser.arrange(|state| state.environment.platform = Platform::MacOs);
    assert_left("macos", browser);
}

#[test]
fn a_sidebar_on_the_right_holds_the_buttons_in_the_corner() {
    let browser = on_the_right(lived_in("valley-mist"));
    let corner = |_: &Screen| Rect::new(WINDOW.width - 340.0, 0.0, 340.0, HEIGHT);
    assert_part("window-right", browser, |_| {}, corner);
}
