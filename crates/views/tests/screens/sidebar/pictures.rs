//! What the sidebar looks like.

use super::furnished::{row, with_sidebar};
use super::scenes::{busy, empty, in_french, lived_in, pebbles, worlds};
use super::studio::{around, assert_part};
use crate::support::Screen;
use solstice_application::features::command_bar::CommandBarCommand;
use solstice_application::features::sidebar::Renaming;
use solstice_application::features::windows::WindowCommand;
use solstice_application::ports::engine::EngineEvent;
use solstice_domain::geometry::Rect;
use solstice_testkit::browser::{Browser, WINDOW};
use solstice_ui::PointerButton;
use solstice_ui::prelude::Role;
use solstice_ui::testing::role;

/// The address pill, when the site is shown at this size.
#[expect(clippy::unwrap_used, reason = "a helper that fails fails its test")]
fn assert_zoomed(name: &str, mut browser: Browser, factor: f64) {
    let tab = browser.active_tab().unwrap();
    browser.report(EngineEvent::ZoomChanged { tab, factor });
    let pill = around(role(Role::Button).containing("journal.example.edu"));
    assert_part(&format!("sidebar-{name}"), browser, |_| {}, pill);
}

#[test]
fn the_address_of_a_site_that_is_zoomed() {
    assert_zoomed("zoomed", lived_in("first-light"), 1.25);
}

#[test]
fn a_narrow_one_at_night_in_french() {
    let browser = with_sidebar(in_french(lived_in("moonless")), |sidebar| {
        sidebar.width = 184.0;
    });
    assert_zoomed("zoomed-narrow-night", browser, 2.0 / 3.0);
}

/// The whole height of the window, up to the edge of the card.
fn assert_looks(name: &str, browser: Browser, act: impl FnOnce(&mut Screen)) {
    let part = |screen: &Screen| {
        let width = screen.state().window().sidebar.width;
        Rect::new(0.0, 0.0, width + 24.0, WINDOW.height)
    };
    assert_part(&format!("sidebar-{name}"), browser, act, part);
}

#[test]
fn a_sidebar_with_a_bit_of_everything() {
    assert_looks("day", lived_in("first-light"), |screen| {
        screen.hover(row("The morning edition"));
    });
}

#[test]
fn the_same_one_at_night_in_french() {
    assert_looks("night", in_french(lived_in("moonless")), |screen| {
        screen.hover(role(Role::Heading).named("Aujourd’hui"));
    });
}

#[test]
fn a_pebble_for_every_state_of_a_favourite() {
    let area = around(role(Role::List).named("Favourites"));
    assert_part("sidebar-pebbles", pebbles("first-light"), |_| {}, area);
}

#[test]
fn a_space_where_nothing_was_opened_yet() {
    assert_looks("empty", in_french(empty("ripe-field")), |_| {});
}

#[test]
fn pages_and_files_on_their_way() {
    assert_looks("busy", busy("clear-noon"), |_| {});
}

#[test]
fn a_narrow_sidebar_cuts_the_titles_and_nothing_else() {
    let browser = with_sidebar(in_french(lived_in("after-rain")), |sidebar| {
        sidebar.width = 184.0;
    });
    assert_looks("narrow", browser, |_| {});
}

#[test]
fn rows_chosen_together_and_a_name_being_typed() {
    let browser = lived_in("slow-dusk");
    let space = &browser.state().workspace.spaces()[0];
    let (today, last) = (space.today.clone(), space.today[4]);
    let browser = with_sidebar(browser, |sidebar| {
        sidebar.selection = [today[0], today[2]].into();
        sidebar.renaming = Some(Renaming::Item(last));
    });
    assert_looks("chosen", browser, |_| {});
}

#[test]
fn half_way_between_two_spaces() {
    let browser = with_sidebar(worlds(12), |sidebar| sidebar.swipe = Some(100.0));
    assert_looks("swipe", browser, |_| {});
}

#[test]
fn a_private_window() {
    let mut browser = in_french(lived_in("first-light"));
    browser.send(WindowCommand::NewPrivate);
    browser.send(CommandBarCommand::Close);
    assert_looks("private", browser, |_| {});
}

#[test]
fn a_row_about_to_land_between_two_others() {
    assert_looks("dropping", lived_in("low-sun"), |screen| {
        screen.hover(row("Weather"));
        screen.press_button(PointerButton::Primary);
        let [x, y] = screen.bounds(row("Handbook")).center();
        screen.move_pointer(x, y);
        screen.move_pointer(x + 20.0, y + 12.0);
    });
}

fn assert_menu(name: &str, browser: Browser, title: &str) {
    let open = |screen: &mut Screen| screen.secondary_click(row(title));
    let menu = around(role(Role::Menu));
    assert_part(&format!("menu-{name}"), browser, open, menu);
}

#[test]
fn the_menu_of_a_tab() {
    assert_menu("tab", lived_in("first-light"), "The morning edition");
}

#[test]
fn the_menu_of_a_folder_at_night_in_french() {
    assert_menu("folder", in_french(lived_in("moonless")), "House hunting");
}
