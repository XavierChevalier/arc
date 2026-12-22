//! Rows picked up with the pointer and put down somewhere else.

use super::furnished::{Home, Known, known, row, with_sidebar};
use crate::support::{Screen, screen};
use solstice_application::Command;
use solstice_application::features::tabs::TabCommand;
use solstice_domain::ids::ItemId;
use solstice_domain::workspace::{Container, Destination};
use solstice_ui::PointerButton;
use solstice_ui::prelude::{Key, Role};
use solstice_ui::scene::Command as Paint;
use solstice_ui::testing::{Query, role};
use solstice_views::Look;

/// Picks a row up and carries it over another, at this share of its height.
fn carry(screen: &mut Screen, title: &str, over: impl Into<Query>, share: f32) {
    screen.hover(row(title));
    screen.press_button(PointerButton::Primary);
    let over = screen.bounds(over);
    let [x, _] = over.center();
    let y = over.y + over.height * share;
    screen.move_pointer(x, y - 3.0);
    screen.move_pointer(x, y);
}

fn drop(screen: &mut Screen) -> Vec<Command> {
    screen.take_messages();
    screen.release_button(PointerButton::Primary);
    screen.take_messages()
}

fn moved(item: impl Into<ItemId>, to: Destination) -> Command {
    let items = vec![item.into()];
    TabCommand::Move { items, to }.into()
}

#[test]
fn a_row_lands_above_or_below_the_one_under_the_pointer() {
    for (share, index) in [(0.2, 2), (0.8, 3)] {
        let known = known();
        let mut screen = screen(known.browser);
        carry(&mut screen, "News", row("Talk"), share);
        let to = Destination::Today {
            space: known.space,
            index,
        };
        assert_eq!(drop(&mut screen), [moved(known.news, to)]);
    }
}

#[test]
fn a_row_dropped_on_a_folder_goes_inside() {
    let known = known();
    let mut screen = screen(known.browser);
    carry(&mut screen, "News", row("Flats"), 0.5);
    drop(&mut screen);
    let workspace = &screen.state().state().workspace;
    let place = workspace.locate(ItemId::from(known.news)).unwrap();
    assert_eq!(place.container, Container::Folder(known.flats));
}

#[test]
fn a_tab_of_the_day_dropped_among_the_pinned_ones_is_pinned() {
    let known = known();
    let mut screen = screen(known.browser);
    carry(&mut screen, "News", row("Handbook"), 0.2);
    let to = Destination::Pinned {
        space: known.space,
        index: 0,
    };
    assert_eq!(drop(&mut screen), [moved(known.news, to)]);
}

#[test]
fn a_first_favourite_finds_a_place_that_opens_under_it() {
    let known = known();
    let mut screen = screen(known.browser);
    let favorites = role(Role::List).named("Favourites");
    let closed = screen.bounds(&favorites).height;
    carry(&mut screen, "News", &favorites, 0.5);
    screen.settle();
    assert!(screen.bounds(&favorites).height > closed + 20.0);
    drop(&mut screen);
    screen.settle();
    assert!(screen.exists(role(Role::ListItem).named("News").within(&favorites)));
    assert!(!screen.exists(row("News")));
}

#[test]
fn a_row_goes_between_two_favourites() {
    let mut home = Home::new();
    home.favorite("https://one.example.com/", "One");
    home.favorite("https://two.example.com/", "Two");
    let news = home.today("https://news.example.com/", "News");
    let profile = home.workspace.profiles()[0].id;
    let mut screen = screen(home.browser());
    let two = screen.bounds(role(Role::ListItem).named("Two"));
    carry(&mut screen, "News", role(Role::ListItem).named("Two"), 0.5);
    screen.move_pointer(two.x + 4.0, two.center()[1]);
    let to = Destination::Favorites { profile, index: 1 };
    assert_eq!(drop(&mut screen), [moved(news, to)]);
}

#[test]
fn a_row_dropped_on_the_icon_of_a_space_goes_there() {
    let mut home = Home::new();
    let news = home.today("https://news.example.com/", "News");
    let garden = home.add_space("Garden", "leaf", "after-rain");
    let mut screen = screen(home.browser());
    carry(&mut screen, "News", role(Role::Tab).named("Garden"), 0.5);
    let go = TabCommand::MoveToSpace {
        items: vec![news.into()],
        space: garden,
    };
    assert_eq!(drop(&mut screen), [go.into()]);
}

#[test]
fn a_closed_folder_opens_when_something_rests_on_it() {
    let Known {
        mut browser, flats, ..
    } = known();
    browser.arrange(|state| state.workspace.set_collapsed(flats, true).unwrap());
    let mut screen = screen(browser);
    carry(&mut screen, "News", row("Flats"), 0.5);
    screen.advance(300.0);
    assert_eq!(screen.find(row("Flats")).expanded, Some(false));
    screen.advance(500.0);
    assert_eq!(screen.find(row("Flats")).expanded, Some(true));
}

#[test]
fn a_space_comes_when_something_rests_on_its_icon() {
    let mut home = Home::new();
    home.today("https://news.example.com/", "News");
    let garden = home.add_space("Garden", "leaf", "after-rain");
    let mut screen = screen(home.browser());
    carry(&mut screen, "News", role(Role::Tab).named("Garden"), 0.5);
    screen.advance(900.0);
    assert_eq!(screen.state().window().space, garden);
    // It is still in the hand, and lands in the other space.
    screen.settle();
    let day = role(Role::Heading).named("Today");
    let day = screen.bounds(day.within(role(Role::Tree).containing("Garden")));
    screen.move_pointer(day.center()[0], day.bottom() + 60.0);
    drop(&mut screen);
    let workspace = &screen.state().state().workspace;
    let today = &workspace.space(garden).unwrap().today;
    assert_eq!(today.len(), 1);
}

#[test]
fn rows_chosen_together_move_together() {
    let known = known();
    let rows: Vec<ItemId> = vec![known.news.into(), known.map.into()];
    let browser = with_sidebar(known.browser, |sidebar| {
        sidebar.selection = rows.iter().copied().collect();
    });
    let mut screen = screen(browser);
    carry(&mut screen, "News", row("Handbook"), 0.2);
    let to = Destination::Pinned {
        space: known.space,
        index: 0,
    };
    let together = TabCommand::Move { items: rows, to };
    assert_eq!(drop(&mut screen), [together.into()]);
}

#[test]
fn a_line_shows_where_the_row_would_land() {
    let known = known();
    let palette = known.browser.state().palette(known.browser.window());
    let accent = Look::new(palette).tokens.colors.accent;
    let mut screen = screen(known.browser);
    carry(&mut screen, "News", row("Talk"), 0.8);
    let foot = screen.bounds(row("Talk")).bottom();
    let line = screen.scene().commands.iter().any(|paint| {
        matches!(paint, Paint::Quad(quad) if quad.fill == accent.into()
            && quad.rect.width > 100.0
            && (quad.rect.center()[1] - foot).abs() < 4.0)
    });
    assert!(line);
}

#[test]
fn escape_puts_the_row_back_where_it_was() {
    let known = known();
    let mut screen = screen(known.browser);
    carry(&mut screen, "News", row("Handbook"), 0.2);
    screen.press_key(Key::Escape);
    assert_eq!(drop(&mut screen), []);
}

#[test]
fn rows_glide_to_their_new_place() {
    let known = known();
    let mut screen = screen(known.browser);
    let start = screen.bounds(row("Talk")).y;
    screen.set(|browser| browser.send(TabCommand::Close(known.news.into())));
    screen.advance(50.0);
    let between = screen.bounds(row("Talk")).y;
    screen.settle();
    let end = screen.bounds(row("Talk")).y;
    assert!(end < between && between < start, "{start} {between} {end}");
}
