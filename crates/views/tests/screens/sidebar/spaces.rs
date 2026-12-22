//! The spaces: their name, the horizon, and going from one to the other.

use super::furnished::{Home, known, row, with_sidebar};
use super::scenes::worlds;
use crate::support::{Screen, screen};
use solstice_application::features::sidebar::{Renaming, SidebarCommand};
use solstice_application::features::spaces::SpaceCommand;
use solstice_application::features::windows::WindowCommand;
use solstice_domain::ids::SpaceId;
use solstice_testkit::browser::Browser;
use solstice_ui::prelude::{Key, Role};
use solstice_ui::testing::{Query, button, role};

/// Three spaces, the first one on screen. Each has a tab of the day.
fn three_spaces() -> (Browser, [SpaceId; 3]) {
    let mut home = Home::new();
    let first = home.space();
    let garden = home.add_space("Garden", "leaf", "after-rain");
    let studio = home.add_space("Studio", "palette", "slow-dusk");
    let mut tab = |space, title: &str| {
        let place = solstice_domain::workspace::Destination::Today { space, index: 0 };
        let url = format!("https://{}.example.com/", title.to_lowercase());
        home.tab(place, &url, title);
    };
    tab(first, "News");
    tab(garden, "Seeds");
    tab(studio, "Sketches");
    (home.browser(), [first, garden, studio])
}

fn sun(name: &str) -> Query {
    role(Role::Tab).containing(name)
}

fn heading(name: &str) -> Query {
    role(Role::Heading)
        .named(name)
        .within(role(Role::Navigation))
}

fn sidebar() -> Query {
    role(Role::Navigation)
}

#[test]
fn an_icon_on_the_horizon_goes_to_its_space() {
    let (browser, [_, garden, _]) = three_spaces();
    let mut screen = screen(browser);
    screen.click(sun("Garden"));
    assert_eq!(screen.messages(), [SpaceCommand::Switch(garden).into()]);
    screen.settle();
    assert!(screen.find(sun("Garden")).selected);
    assert!(!screen.find(sun("Home")).selected);
    assert!(screen.exists(row("Seeds")) && !screen.exists(row("News")));
}

#[test]
fn the_space_on_screen_rises_above_the_others() {
    let (browser, [_, garden, _]) = three_spaces();
    let mut screen = screen(browser);
    let height = |screen: &Screen, name: &str| {
        let bounds = screen.bounds(solstice_ui::testing::key("disc").within(sun(name)));
        bounds.center()[1]
    };
    assert!(height(&screen, "Home") < height(&screen, "Garden") - 5.0);
    screen.set(|browser| browser.send(SpaceCommand::Switch(garden)));
    screen.settle();
    assert!(height(&screen, "Garden") < height(&screen, "Home") - 5.0);
}

#[test]
fn arrows_go_along_the_horizon() {
    let (browser, _) = three_spaces();
    let mut screen = screen(browser);
    for _ in 0..40 {
        if screen.is_focused(sun("Home")) {
            break;
        }
        screen.press_key(Key::Tab);
    }
    screen.press_key(Key::ArrowRight);
    assert!(screen.is_focused(sun("Garden")));
    screen.press_key(Key::Enter);
    screen.settle();
    assert!(screen.find(sun("Garden")).selected);
}

#[test]
fn two_fingers_pull_the_next_space_in() {
    let (browser, _) = three_spaces();
    let mut screen = screen(browser);
    let start = screen.bounds(row("News")).x;
    screen.swipe(sidebar(), -60.0, 0.0);
    // The gap between two spaces goes along: it adds a pixel or two.
    assert!((screen.bounds(row("News")).x - start + 60.0).abs() < 3.0);
    let coming = screen.bounds(row("Seeds")).x;
    let edge = screen.bounds(sidebar()).right();
    assert!(coming < edge && coming > start, "{coming} up to {edge}");
}

#[test]
fn a_short_swipe_comes_back_and_a_long_one_goes_to_the_next_space() {
    for (distance, arrives) in [(-20.0, "Home"), (-180.0, "Garden")] {
        let (browser, _) = three_spaces();
        let mut screen = screen(browser);
        screen.swipe(sidebar(), distance, 0.0);
        screen.advance(300.0);
        screen.settle();
        assert!(screen.find(sun(arrives)).selected, "{distance}");
        assert_eq!(screen.state().window().sidebar.swipe, None);
    }
}

#[test]
fn a_quick_flick_is_enough_to_go_to_the_next_space() {
    let (browser, _) = three_spaces();
    let mut screen = screen(browser);
    for _ in 0..4 {
        screen.swipe(sidebar(), -12.0, 0.0);
        screen.advance(8.0);
    }
    screen.advance(300.0);
    screen.settle();
    assert!(screen.find(sun("Garden")).selected);
}

#[test]
fn the_colours_of_the_window_are_between_two_spaces_during_a_swipe() {
    let (browser, _) = three_spaces();
    let mut screen = screen(browser);
    let sky = |screen: &Screen| format!("{:?}", screen.scene().commands.first());
    let before = sky(&screen);
    screen.swipe(sidebar(), -100.0, 0.0);
    let between = sky(&screen);
    screen.swipe(sidebar(), -100.0, 0.0);
    screen.advance(300.0);
    screen.settle();
    let after = sky(&screen);
    assert!(before != between && between != after && before != after);
}

#[test]
fn a_space_is_renamed_where_its_name_is() {
    let (browser, [first, ..]) = three_spaces();
    let mut screen = screen(browser);
    screen.double_click(heading("Home"));
    let start = SidebarCommand::StartRenaming(Renaming::Space(first));
    assert_eq!(screen.take_messages(), [start.into()]);
    screen.type_text("House");
    screen.press_key(Key::Enter);
    assert!(screen.exists(heading("House")));
    assert_eq!(screen.state().state().workspace.spaces()[0].name, "House");
}

#[test]
fn the_menu_of_a_space_also_opens_from_its_button() {
    let (browser, [first, ..]) = three_spaces();
    let mut screen = screen(browser);
    screen.hover(heading("Home"));
    screen.click(button("Options of Home"));
    screen.click(role(Role::MenuItem).named("Edit space…"));
    assert_eq!(
        screen.messages(),
        [SpaceCommand::StartEditing(first).into()]
    );
}

#[test]
fn spaces_are_put_in_another_order_by_hand() {
    let (browser, [first, ..]) = three_spaces();
    let mut screen = screen(browser);
    screen.drag_to(sun("Home"), sun("Studio"));
    let order = SpaceCommand::Move {
        space: first,
        index: 3,
    };
    assert_eq!(screen.messages(), [order.into()]);
}

#[test]
fn a_new_space_starts_next_to_the_others() {
    let (browser, _) = three_spaces();
    let mut screen = screen(browser);
    screen.click(button("New space"));
    assert_eq!(screen.messages(), [SpaceCommand::StartCreating.into()]);
}

#[test]
fn when_there_are_too_many_the_rest_are_in_a_menu() {
    let mut screen = screen(worlds(14));
    let shown = screen.find_all(role(Role::Tab)).len();
    assert!(shown < 14 && shown > 3, "{shown}");
    screen.click(button("All spaces"));
    screen.click(role(Role::MenuItemCheckBox).named("Space 14"));
    screen.settle();
    // The horizon follows.
    assert!(screen.find(sun("Space 14")).selected);
}

#[test]
fn a_space_says_whose_cookies_it_uses_as_soon_as_there_is_a_choice() {
    let alone = screen(three_spaces().0);
    assert!(!alone.exists(role(Role::Label).named("Personal").within(sidebar())));
    let several = screen(worlds(4));
    assert!(several.exists(role(Role::Label).named("Personal").within(sidebar())));
    assert!(several.exists(role(Role::Tab).containing("Space 2").containing("Work")));
}

#[test]
fn a_private_window_says_so_and_has_no_space_to_add() {
    let mut browser = known().browser;
    browser.send(WindowCommand::NewPrivate);
    let screen = screen(browser);
    assert!(screen.exists(role(Role::Status).named("Private window")));
    assert!(!screen.exists(button("New space")));
    assert!(!screen.exists(heading("Home")));
}

#[test]
fn a_space_being_renamed_ignores_the_pointer_shortcuts_of_its_row() {
    let (browser, [first, ..]) = three_spaces();
    let browser = with_sidebar(browser, |sidebar| {
        sidebar.renaming = Some(Renaming::Space(first));
    });
    let mut screen = screen(browser);
    screen.press_key(Key::Escape);
    assert_eq!(screen.messages(), [SidebarCommand::StopRenaming.into()]);
    assert!(screen.exists(heading("Home")));
}
