//! Going there with the fingers.

use super::*;

fn width(browser: &Browser) -> f32 {
    let layout = browser.state().layout(browser.window());
    layout.sidebar.unwrap().width
}

#[test]
fn the_strip_follows_the_fingers_until_they_leave() {
    let (mut browser, [home, ..], _) = three_spaces();
    browser.send(SpaceCommand::Swipe(30.0));
    browser.send(SpaceCommand::Swipe(12.5));
    assert_eq!(browser.window().sidebar.swipe, Some(42.5));
    assert_eq!(browser.window().space, home);
    browser.send(SpaceCommand::EndSwipe(0.0));
    assert_eq!(browser.window().sidebar.swipe, None);
}

#[test]
fn a_long_swipe_settles_on_the_next_space_and_a_short_one_does_not() {
    let (mut browser, [home, work, _], [_, work_tab, _]) = three_spaces();
    let width = width(&browser);
    browser.send(SpaceCommand::Swipe(0.4 * width));
    browser.send(SpaceCommand::EndSwipe(0.0));
    assert_eq!(browser.window().space, home);
    browser.send(SpaceCommand::Swipe(0.6 * width));
    browser.send(SpaceCommand::EndSwipe(0.0));
    assert_eq!(browser.window().space, work);
    assert_eq!(browser.active_tab(), Some(work_tab));
}

#[test]
fn a_flick_is_enough() {
    let (mut browser, [_, work, _], _) = three_spaces();
    browser.send(SpaceCommand::Swipe(15.0));
    browser.send(SpaceCommand::EndSwipe(2_000.0));
    assert_eq!(browser.window().space, work);
}

#[test]
fn numbers_that_make_no_sense_are_ignored() {
    let (mut browser, [home, ..], _) = three_spaces();
    browser.send(SpaceCommand::Swipe(f32::NAN));
    browser.send(SpaceCommand::Swipe(f32::INFINITY));
    browser.send(SpaceCommand::EndSwipe(f32::NAN));
    assert_eq!(browser.window().space, home);
    assert_eq!(browser.window().sidebar.swipe, None);
}
