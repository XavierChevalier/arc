//! A site is as large as the user made it, in every tab and at every launch.

use crate::act::launch;
use crate::elements::{Query, button};
use crate::page::{Color, page, paper};
use crate::session::Session;
use solstice_testkit::web_server::Site;
use solstice_ui::input::{Input, Modifiers, WheelDelta};
use std::path::Path;

const LAGOON: Color = [30, 120, 140];

fn site() -> Site {
    let script = "<script>const say = () => document.title = `at ${devicePixelRatio.toFixed(2)}`;
        addEventListener('resize', say); say()</script>";
    Site::new()
        .page("/", paper("", LAGOON, script))
        .page("/next", paper("", LAGOON, script))
}

fn badge() -> Query {
    button("Shown at 110%. Return to actual size")
}

fn turn_the_wheel_with_control(session: &mut Session) {
    session.hover(page());
    session.input(Input::ModifiersChanged(Modifiers::CONTROL));
    session.input(Input::Wheel(WheelDelta::Lines { x: 0.0, y: 3.0 }));
    session.input(Input::ModifiersChanged(Modifiers::NONE));
}

pub(crate) fn make_a_site_larger_with_the_wheel(directory: &Path) {
    let mut session = launch(directory, site());
    session.visit("/", "at 1.00");
    // Chromium drops what comes before a page shows anything.
    session.wait_for_color(LAGOON);
    turn_the_wheel_with_control(&mut session);
    session.wait_for_page("at 1.10");
    session.find(badge());
    session.visit("/next", "at 1.10");
    session.quit();
}

pub(crate) fn find_it_as_large_and_bring_it_back(directory: &Path) {
    let mut session = launch(directory, site());
    session.wait_for_page("at 1.10");
    session.click(badge());
    session.wait_for_page("at 1.00");
    session.wait_until_gone(badge());
    session.quit();
}
