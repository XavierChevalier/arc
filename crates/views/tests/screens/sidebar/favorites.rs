//! The pebbles at the top.

use super::furnished::{Home, wake};
use crate::support::{Screen, screen};
use solstice_application::features::tabs::TabCommand;
use solstice_domain::ids::TabId;
use solstice_ui::prelude::{Key, Role};
use solstice_ui::testing::{Query, role};

fn pebble(title: &str) -> Query {
    role(Role::ListItem).named(title)
}

/// Mail, then as many more, one per row of letters.
fn with_favorites(count: usize) -> (Screen, Vec<TabId>) {
    let mut home = Home::new();
    let tabs: Vec<_> = (0..count)
        .map(|index| {
            home.favorite(
                &format!("https://{index}.example.com/"),
                &format!("No {index}"),
            )
        })
        .collect();
    let mut browser = home.browser();
    wake(&mut browser, &tabs[..1], |_| {});
    (screen(browser), tabs)
}

#[test]
fn a_pebble_shows_its_site_and_rings_while_it_is_on_screen() {
    let (mut screen, tabs) = with_favorites(3);
    screen.click(pebble("No 1"));
    let show = TabCommand::Activate(tabs[1].into());
    assert_eq!(screen.messages(), [show.into()]);
    assert!(screen.find(pebble("No 1")).selected);
    assert!(!screen.find(pebble("No 0")).selected);
}

#[test]
fn pebbles_fill_the_width_and_go_on_below() {
    let (screen, _) = with_favorites(7);
    let place = |index: usize| screen.bounds(pebble(&format!("No {index}")));
    let sidebar = screen.bounds(role(Role::Navigation));
    assert!((place(0).x - sidebar.x).abs() < 1.0);
    assert!((place(4).right() - sidebar.right()).abs() < 1.0);
    assert!(place(5).y > place(4).bottom());
    assert!((place(5).x - place(0).x).abs() < 1.0);
}

#[test]
fn arrows_cross_the_pebbles_in_every_direction() {
    let (mut screen, _) = with_favorites(7);
    for _ in 0..40 {
        if screen.is_focused(pebble("No 0")) {
            break;
        }
        screen.press_key(Key::Tab);
    }
    screen.press_key(Key::ArrowRight);
    screen.press_key(Key::ArrowDown);
    assert!(screen.is_focused(pebble("No 6")));
}

#[test]
fn the_middle_button_puts_a_favourite_to_sleep() {
    let (mut screen, tabs) = with_favorites(2);
    assert_eq!(screen.find(pebble("No 0")).description, None);
    screen.middle_click(pebble("No 0"));
    let close = TabCommand::Close(tabs[0].into());
    assert_eq!(screen.messages(), [close.into()]);
    let asleep = screen.find(pebble("No 0")).description;
    assert_eq!(asleep.as_deref(), Some("Asleep"));
}

#[test]
fn the_name_of_a_favourite_is_in_its_tooltip() {
    let (mut screen, _) = with_favorites(2);
    screen.hover(pebble("No 1"));
    screen.advance(1000.0);
    assert_eq!(screen.tooltip(), Some("No 1"));
}
