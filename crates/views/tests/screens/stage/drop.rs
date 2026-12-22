//! Rows of the sidebar dropped on the card.

use super::situations::{reading, split, two_panes};
use solstice_application::Command;
use solstice_application::features::splits::SplitCommand;
use solstice_application::features::tabs::TabCommand;
use solstice_domain::geometry::Rect;
use solstice_domain::ids::{ItemId, TabId};
use solstice_domain::workspace::SplitSide;
use solstice_testkit::browser::{Browser, WINDOW};
use solstice_ui::PointerButton;
use solstice_ui::prelude::*;
use solstice_ui::testing::{Harness, key};
use solstice_views::{DraggedItems, NoImages};

type Screen = Harness<Browser, Command>;

/// The window, with a row to pick up in the place of the sidebar.
fn with_a_row(browser: Browser, items: Vec<ItemId>) -> Screen {
    let view = move |browser: &Browser| {
        let window = browser.window_id();
        let window = solstice_views::window(browser.state(), window, &NoImages, browser.now(), 0);
        let row = row()
            .key("row")
            .absolute()
            .left(20.0)
            .top(300.0)
            .size(120.0, 30.0);
        column()
            .full()
            .child(window)
            .child(row.draggable(DraggedItems(items.clone())))
    };
    Harness::new(browser, view).size(WINDOW.width, WINDOW.height)
}

fn carry(screen: &mut Screen, x: f32, y: f32) {
    screen.move_pointer(40.0, 310.0);
    screen.press_button(PointerButton::Primary);
    screen.move_pointer(200.0, 320.0);
    screen.move_pointer(x, y);
    screen.settle();
}

fn card(browser: &Browser) -> Rect {
    browser.state().layout(browser.window()).card
}

fn another_tab(browser: &mut Browser, back_to: TabId) -> TabId {
    let tab = browser.open("https://tram.example/");
    browser.activate(back_to);
    tab
}

#[test]
fn a_tab_dropped_near_an_edge_goes_there_beside_the_page() {
    let sides = [
        (0.05, 0.5, SplitSide::Left),
        (0.95, 0.5, SplitSide::Right),
        (0.5, 0.05, SplitSide::Top),
        (0.5, 0.95, SplitSide::Bottom),
    ];
    for (x, y, side) in sides {
        let (mut browser, page) = reading();
        let tab = another_tab(&mut browser, page);
        let card = card(&browser);
        let mut screen = with_a_row(browser, vec![tab.into()]);
        carry(
            &mut screen,
            card.x + x * card.width,
            card.y + y * card.height,
        );
        screen.release_button(PointerButton::Primary);
        let target = page.into();
        let split = SplitCommand::With { target, tab, side };
        assert_eq!(screen.messages(), [Command::from(split)]);
    }
}

#[test]
fn the_room_it_would_take_shows_while_it_is_carried() {
    let (mut browser, page) = reading();
    let tab = another_tab(&mut browser, page);
    let card = card(&browser);
    let mut screen = with_a_row(browser, vec![tab.into()]);
    assert!(!screen.exists(key("drop-room")));
    carry(&mut screen, card.x + 20.0, card.center().y);
    let left = screen.bounds(key("drop-room"));
    assert!((left.x - card.x).abs() < 1.0 && left.width < 0.6 * card.width);
    screen.move_pointer(card.right() - 20.0, card.center().y);
    screen.settle();
    let right = screen.bounds(key("drop-room"));
    assert!((right.x + right.width - card.right()).abs() < 1.0);
    screen.release_button(PointerButton::Primary);
    screen.settle();
    assert!(!screen.exists(key("drop-room")));
}

#[test]
fn a_tab_dropped_on_a_split_goes_next_to_the_pane_under_the_pointer() {
    let (mut browser, tabs) = two_panes();
    let tab = another_tab(&mut browser, tabs[0]);
    let second = browser.state().layout(browser.window()).panes[1].rect;
    let mut screen = with_a_row(browser, vec![tab.into()]);
    carry(&mut screen, second.right() - 10.0, second.center().y);
    screen.release_button(PointerButton::Primary);
    let split = SplitCommand::With {
        target: tabs[1].into(),
        tab,
        side: SplitSide::Right,
    };
    assert_eq!(screen.messages(), [Command::from(split)]);
}

#[test]
fn a_tab_dropped_on_an_empty_card_shows() {
    let (mut browser, tab) = reading();
    let space = browser.window().space;
    super::situations::on_window(&mut browser, |window| {
        window.active.remove(&space);
    });
    assert_eq!(browser.active_tab(), None);
    let middle = card(&browser).center();
    let mut screen = with_a_row(browser, vec![tab.into()]);
    carry(&mut screen, middle.x, middle.y);
    screen.release_button(PointerButton::Primary);
    let show = TabCommand::Activate(tab.into());
    assert_eq!(screen.messages(), [Command::from(show)]);
}

#[test]
fn a_page_cannot_be_split_with_itself() {
    let (browser, page) = reading();
    let card = card(&browser);
    let mut screen = with_a_row(browser, vec![page.into()]);
    carry(&mut screen, card.x + 20.0, card.center().y);
    assert!(!screen.exists(key("drop-room")));
}

#[test]
fn away_from_the_edges_a_tab_takes_the_whole_card() {
    let (mut browser, page) = reading();
    let tab = another_tab(&mut browser, page);
    let card = card(&browser);
    let mut screen = with_a_row(browser, vec![tab.into()]);
    carry(&mut screen, card.center().x, card.center().y);
    let room = screen.bounds(key("drop-room"));
    assert!((room.width - card.width).abs() < 1.0 && (room.height - card.height).abs() < 1.0);
    screen.release_button(PointerButton::Primary);
    let show = TabCommand::Activate(tab.into());
    assert_eq!(screen.messages(), [Command::from(show)]);
}

#[test]
fn a_full_split_takes_no_more_but_can_give_its_place() {
    let urls = [
        "https://a.example/",
        "https://b.example/",
        "https://c.example/",
        "https://d.example/",
    ];
    let (mut browser, tabs) = split(SplitSide::Right, &urls.map(|url| (url, "Page")));
    let tab = another_tab(&mut browser, tabs[0]);
    let card = card(&browser);
    let mut screen = with_a_row(browser, vec![tab.into()]);
    carry(&mut screen, card.x + 20.0, card.center().y);
    screen.release_button(PointerButton::Primary);
    let show = TabCommand::Activate(tab.into());
    assert_eq!(screen.messages(), [Command::from(show)]);
}
