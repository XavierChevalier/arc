//! Two fingers on the sidebar: what they hold follows them, and nothing jumps when they come or go.

#![allow(clippy::unwrap_used, reason = "a helper that fails fails its test")]

use super::furnished::{Home, row};
use super::scenes::worlds;
use crate::support::{Screen, screen};
use solstice_domain::workspace::Destination;
use solstice_testkit::browser::Browser;
use solstice_ui::prelude::Role;
use solstice_ui::scene::{Command as Paint, Fill};
use solstice_ui::testing::{Query, key, role};
use std::collections::BTreeMap;

fn sidebar() -> Query {
    role(Role::Navigation)
}

fn strip(space: &str) -> Query {
    role(Role::Tree).containing(space)
}

/// Three spaces, each with a tab of the day.
fn three_spaces() -> Browser {
    let mut home = Home::new();
    home.today("https://news.example.com/", "News");
    for (name, icon, sky) in [
        ("Garden", "leaf", "after-rain"),
        ("Studio", "palette", "slow-dusk"),
    ] {
        let space = home.add_space(name, icon, sky);
        let place = Destination::Today { space, index: 0 };
        home.tab(place, "https://seeds.example.com/", "Seeds");
    }
    home.browser()
}

/// The fingers go by this much at each of so many frames.
fn swipe(screen: &mut Screen, by: f32, frames: usize) {
    for _ in 0..frames {
        screen.swipe(sidebar(), by, 0.0);
        screen.advance(16.0);
    }
}

/// The first colour of the sky.
fn sky(screen: &Screen) -> [f32; 3] {
    let first = screen
        .scene()
        .commands
        .iter()
        .find_map(|paint| match paint {
            Paint::Quad(quad) => match &quad.fill {
                Fill::Linear { stops, .. } => stops.first().map(|stop| stop.color),
                Fill::Solid(_) => None,
            },
            _ => None,
        });
    let color = first.unwrap();
    [color.r, color.g, color.b]
}

#[test]
fn a_second_swipe_takes_the_spaces_where_they_are() {
    let mut screen = screen(three_spaces());
    swipe(&mut screen, -40.0, 4);
    // The fingers have left, and the strip is on its way to the next space.
    screen.advance(130.0);
    let garden = strip("Garden");
    let before = screen.bounds(&garden).x;
    let colors = sky(&screen);
    let place = screen.bounds(sidebar()).x;
    assert!(before - place > 8.0, "it is already there: {before}");
    screen.swipe(sidebar(), -2.0, 0.0);
    let after = screen.bounds(&garden).x;
    assert!((after - before).abs() < 6.0, "{before} jumps to {after}");
    for (before, after) in colors.into_iter().zip(sky(&screen)) {
        assert!(
            (before - after).abs() < 0.03,
            "the sky goes from {before} to {after}"
        );
    }
}

#[test]
fn a_strip_that_is_thrown_does_not_stop_on_the_way() {
    let mut screen = screen(three_spaces());
    swipe(&mut screen, -14.0, 6);
    let garden = strip("Garden");
    while screen.state().window().sidebar.swipe.is_some() {
        screen.advance(4.0);
    }
    let released = screen.bounds(&garden).x;
    screen.advance(16.0);
    let next = screen.bounds(&garden).x;
    assert!(released - next > 6.0, "{released} then {next}");
}

#[test]
fn a_space_far_away_is_one_step_away() {
    let mut screen = screen(worlds(9));
    let news = row("The morning edition");
    screen.click(role(Role::Tab).containing("Space 7"));
    let title = role(Role::Heading).named("Space 7").within(sidebar());
    let place = screen.bounds(sidebar());
    let mut came_from = f32::MAX;
    for _ in 0..12 {
        let arriving = screen.bounds(title.clone());
        assert!(arriving.x < place.right() + 60.0, "far away: {arriving:?}");
        assert!(arriving.x <= came_from + 0.5, "it goes back: {arriving:?}");
        came_from = arriving.x;
        // The list that leaves is seen until the other one has taken its place.
        let leaving = screen.dump_layout().contains("Handbook");
        assert!(
            leaving || arriving.x < place.x + 40.0,
            "nothing in the sidebar"
        );
        screen.advance(16.0);
    }
    screen.settle();
    assert!(screen.bounds(title).x < place.x + 60.0 && !screen.exists(news));
}

/// Where the light of the horizon is the strongest.
fn light(screen: &Screen) -> f32 {
    let foot = screen.bounds(key("horizon")).bottom();
    let lit = screen.scene().commands.iter().filter_map(|paint| {
        let Paint::Quad(quad) = paint else {
            return None;
        };
        let Fill::Linear { stops, .. } = &quad.fill else {
            return None;
        };
        let is_light = (quad.rect.height - 2.0).abs() < 0.01 && foot - quad.rect.y < 12.0;
        let brightest = stops
            .iter()
            .max_by(|a, b| a.color.a.total_cmp(&b.color.a))?;
        is_light.then_some((
            brightest.color.a,
            quad.rect.x + brightest.offset * quad.rect.width,
        ))
    });
    let brightest = lit.max_by(|a, b| a.0.total_cmp(&b.0));
    brightest.unwrap().1
}

fn sun(name: &str) -> Query {
    key("disc").within(role(Role::Tab).containing(name))
}

#[test]
fn with_many_spaces_the_horizon_slides_along_with_the_fingers() {
    let mut screen = screen(worlds(14));
    let suns = |screen: &Screen| -> BTreeMap<String, f32> {
        let suns = screen.find_all(role(Role::Tab)).into_iter();
        suns.map(|sun| (sun.name, sun.bounds.x)).collect()
    };
    let mut before = (light(&screen), suns(&screen));
    // Across four spaces and a half.
    for step in 0..180 {
        screen.swipe(sidebar(), -6.0, 0.0);
        screen.advance(16.0);
        let after = (light(&screen), suns(&screen));
        let moved = after.0 - before.0;
        // It hops over the hole between two profiles, never from one space to the next.
        assert!(moved.abs() < 10.0, "the light jumps by {moved} at {step}");
        for (name, x) in &after.1 {
            let moved = before.1.get(name).map_or(0.0, |before| x - before);
            assert!(moved.abs() < 2.0, "{name} jumps by {moved} at {step}");
        }
        before = after;
    }
    assert!(!before.1.keys().any(|name| name.starts_with("Home")));
}

#[test]
fn with_many_spaces_the_light_is_under_the_space_on_screen() {
    let mut screen = screen(worlds(14));
    for name in ["Space 3", "Space 9", "Space 14"] {
        let space = screen.state().state().workspace.spaces();
        let space = space
            .iter()
            .find(|space| space.name == name)
            .expect(name)
            .id;
        let go = solstice_application::features::spaces::SpaceCommand::Switch(space);
        screen.set(|browser| browser.send(go));
        screen.settle();
        let [middle, _] = screen.bounds(sun(name)).center();
        assert!((light(&screen) - middle).abs() < 1.0, "{name}");
    }
}
