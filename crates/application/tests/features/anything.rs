//! Whatever happens, in whatever order, what the browser promises stays true.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "a helper that fails fails its test"
)]

mod deeds;
mod facts;
mod promises;
mod world;

use proptest::prelude::*;
use proptest::sample::select;
use solstice_application::Command;
use solstice_application::features::actions::is_available;
use solstice_application::state::WindowKind;
use solstice_domain::shortcuts::{Platform, catalogue, ids};
use solstice_testkit::browser::Browser;
use std::fmt;
use world::{Pick, World};

/// These show something, which may be there already.
const SHOWS: [&str; 18] = [
    ids::EDIT_ADDRESS,
    ids::NEW_TAB,
    ids::SHOW_ACTIONS,
    ids::FIND,
    ids::RENAME_TAB,
    ids::NEW_SPACE,
    ids::EDIT_SPACE,
    ids::NEW_LIVE_FOLDER,
    ids::NEW_TWEAK,
    ids::SETTINGS,
    ids::IMPORT_DATA,
    ids::CLEAR_BROWSING_DATA,
    ids::CAPTURE,
    ids::CAPTURE_FULL_PAGE,
    ids::LIBRARY,
    ids::ARCHIVE,
    ids::HISTORY,
    ids::DOWNLOADS,
];

/// Something the user, a page or the system does. What it is done to is picked among what exists
/// when its turn comes.
#[derive(Clone, Copy)]
struct Deed {
    name: &'static str,
    run: fn(&mut World, Pick),
}

impl fmt::Debug for Deed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name)
    }
}

fn story() -> impl Strategy<Value = Vec<(Deed, Pick)>> {
    let deeds: Vec<Deed> = deeds::ALL.iter().chain(facts::ALL).copied().collect();
    let pick = (any::<u8>(), any::<u8>()).prop_map(|(one, two)| Pick(one.into(), two.into()));
    proptest::collection::vec((select(deeds), pick), 1..60)
}

/// A computer, and the window in front of the ordinary one when the story begins.
fn scene() -> impl Strategy<Value = (Platform, WindowKind)> {
    let platforms = vec![Platform::Linux, Platform::MacOs];
    let front = vec![WindowKind::Main, WindowKind::Private, WindowKind::Mini];
    (select(platforms), select(front))
}

proptest! {
    #![proptest_config(ProptestConfig { failure_persistence: None, ..ProptestConfig::default() })]

    #[test]
    fn the_browser_keeps_its_promises(story in story(), (platform, front) in scene()) {
        let mut world = World::new(platform, front);
        for (deed, pick) in &story {
            (deed.run)(&mut world, *pick);
            let broken = promises::broken(&mut world);
            prop_assert!(broken.is_empty(), "after {:?}: {:#?}", deed, broken);
        }
    }

    #[test]
    fn what_was_saved_comes_back_after_a_relaunch(story in story(), (platform, front) in scene()) {
        let mut world = World::new(platform, front);
        for (deed, pick) in &story {
            (deed.run)(&mut world, *pick);
            world.listen();
        }
        let before = promises::Kept::of(&world.browser);
        let browser: Browser = world.browser.relaunch();
        prop_assert_eq!(&promises::Kept::of(&browser), &before);
        let saved = browser.documents().clone();
        let again = browser.relaunch();
        prop_assert_eq!(&promises::Kept::of(&again), &before);
        prop_assert_eq!(&again.documents().session, &saved.session);
    }

    #[test]
    fn an_action_that_is_offered_does_something(
        story in story(),
        (platform, front) in scene(),
        choice in any::<prop::sample::Index>(),
    ) {
        let mut world = World::new(platform, front);
        for (deed, pick) in &story {
            (deed.run)(&mut world, *pick);
            world.listen();
        }
        let Some(window) = world.window() else {
            return Ok(());
        };
        let offered = |id: &&str| is_available(world.state(), window, id);
        let offered: Vec<_> = catalogue().map(|action| action.id).filter(offered).collect();
        let action = *choice.get(&offered);
        world.listen();
        let before = promises::seen(&world.browser);
        world.send(Command::Action(action));
        let did_nothing = world.listen().is_empty() && promises::seen(&world.browser) == before;
        prop_assert!(!did_nothing || SHOWS.contains(&action), "{} does nothing", action);
    }
}
