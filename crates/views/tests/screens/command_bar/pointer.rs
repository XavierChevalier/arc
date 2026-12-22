//! The bar and the pointer.

use super::{CommandBarMode, Disposition, bar, highlighted, option, submit, typed};
use crate::support::{Screen, screen};
use solstice_application::features::command_bar::CommandBarCommand;
use solstice_ui::PointerButton;
use solstice_ui::prelude::Role;
use solstice_ui::testing::role;

fn centre_of(screen: &Screen, title: &str) -> [f32; 2] {
    screen.bounds(option(title)).center()
}

#[test]
fn a_click_opens_the_row() {
    let mut screen = screen(typed(bar(CommandBarMode::NewTab), "sol"));
    screen.settle();
    let rows = screen.find_all(role(Role::ListBoxOption));
    let at = rows.iter().position(|row| row.name == "solar panels");
    let [x, y] = centre_of(&screen, "solar panels");
    screen.move_pointer(x, y);
    screen.take_messages();
    screen.press_button(PointerButton::Primary);
    screen.release_button(PointerButton::Primary);
    assert_eq!(screen.messages(), [submit(at, Disposition::NewTab)]);
}

#[test]
fn a_middle_click_opens_the_row_in_the_background() {
    let mut screen = screen(typed(bar(CommandBarMode::NewTab), "sol"));
    screen.settle();
    let rows = screen.find_all(role(Role::ListBoxOption));
    let at = rows.iter().position(|row| row.name == "solfege");
    screen.middle_click(option("solfege"));
    let last = screen.messages().last().cloned();
    assert_eq!(last, Some(submit(at, Disposition::BackgroundTab)));
}

#[test]
fn rows_that_come_under_a_still_pointer_leave_the_highlight_alone() {
    let mut browser = bar(CommandBarMode::NewTab);
    let mut probe = screen(typed(browser, "sol"));
    probe.settle();
    let [x, y] = centre_of(&probe, "solar panels");
    browser = bar(CommandBarMode::NewTab);
    let mut screen = screen(browser);
    screen.move_pointer(x, y);
    screen.set(|browser| {
        *browser = typed(bar(CommandBarMode::NewTab), "sol");
    });
    screen.settle();
    let first = screen.find_all(role(Role::ListBoxOption)).remove(0).name;
    assert_eq!(highlighted(&screen), Some(first));
    screen.move_pointer(x + 1.0, y);
    assert_eq!(highlighted(&screen), Some("solar panels".to_owned()));
}

#[test]
fn a_press_outside_closes_the_bar() {
    let mut screen = screen(bar(CommandBarMode::NewTab));
    screen.click_at(900.0, 780.0);
    assert_eq!(screen.messages(), [CommandBarCommand::Close.into()]);
}

#[test]
fn a_press_on_the_panel_keeps_the_bar_open() {
    let mut screen = screen(typed(bar(CommandBarMode::NewTab), "sol"));
    screen.settle();
    let panel = screen.bounds(role(Role::Dialog));
    screen.click_at(panel.x + 100.0, panel.y + panel.height - 10.0);
    assert_eq!(screen.messages(), []);
}
