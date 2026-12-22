//! What the editor looks like.

use super::editor;
use crate::sidebar::scenes::{in_french, lived_in, worlds};
use crate::sidebar::studio::{around, assert_part};
use crate::support::Screen;
use solstice_application::features::spaces::SpaceCommand;
use solstice_domain::geometry::Rect;
use solstice_testkit::browser::Browser;
use solstice_ui::prelude::Role;
use solstice_ui::testing::{button, role};

fn editing(mut browser: Browser) -> Browser {
    let space = browser.window().space;
    browser.send(SpaceCommand::StartEditing(space));
    browser
}

#[test]
fn a_space_with_three_colours() {
    let browser = editing(lived_in("first-light"));
    assert_part("space-editor-colours", browser, |_| {}, around(editor()));
}

#[test]
fn a_dark_space_and_its_icons() {
    let browser = editing(lived_in("moonless"));
    let open = |screen: &mut Screen| screen.click(button("Icon"));
    assert_part("space-editor-icons", browser, open, around(editor()));
}

#[test]
fn a_new_space_in_french() {
    let mut browser = in_french(worlds(3));
    browser.send(SpaceCommand::StartCreating);
    let editor = role(Role::Dialog).named("Nouvel espace");
    let named = |screen: &mut Screen| screen.type_text("Jardin");
    assert_part("space-editor-new", browser, named, around(editor));
}

#[test]
fn the_sidebar_and_the_editor_side_by_side() {
    let browser = editing(lived_in("low-sun"));
    let half = |_: &Screen| Rect::new(0.0, 0.0, 660.0, 660.0);
    assert_part("space-editor-preview", browser, |_| {}, half);
}
