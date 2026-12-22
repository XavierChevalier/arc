//! Whatever the user does, in whatever order, the rules hold.

mod apply;
mod steps;

use super::*;
use proptest::prelude::*;
use std::collections::BTreeSet;
use steps::{Step, index, steps};

fn after(steps: &[Step]) -> World {
    let mut world = World::furnished();
    for step in steps {
        let _ = world.apply(step);
    }
    world
}

proptest! {
    #[test]
    fn no_sequence_of_operations_breaks_a_rule(steps in steps()) {
        let mut world = World::furnished();
        for step in &steps {
            let before = world.ws.clone();
            if world.apply(step).is_ok() {
                prop_assert_eq!(world.ws.violations(), [], "after {:?}", step);
            } else {
                prop_assert_eq!(&world.ws, &before, "refused but changed: {:?}", step);
            }
        }
    }

    #[test]
    fn arranging_the_sidebar_never_loses_a_tab(steps in steps()) {
        let mut world = World::furnished();
        for step in &steps {
            let before = world.all_tabs();
            let _ = world.apply(step);
            if matches!(step, Step::Arrange(_)) {
                prop_assert_eq!(world.all_tabs(), before, "after {:?}", step);
            }
        }
    }

    #[test]
    fn looking_for_every_tab_finds_what_looking_for_each_one_does(steps in steps()) {
        let world = after(&steps);
        let locations = world.ws.locations();
        prop_assert_eq!(locations.len(), world.ws.tab_count());
        for (tab, location) in locations {
            prop_assert_eq!(world.ws.locate(tab), Some(location));
        }
    }

    #[test]
    fn a_saved_workspace_is_read_back_identical(steps in steps()) {
        let world = after(&steps);
        let file = serde_json::to_string(&world.ws).unwrap();
        prop_assert_eq!(&serde_json::from_str::<Workspace>(&file).unwrap(), &world.ws);
    }

    #[test]
    fn going_to_the_next_tab_and_back_returns_to_the_same_place(steps in steps()) {
        let world = after(&steps);
        for space in world.ws.spaces() {
            for item in world.ws.tab_order(space.id, None) {
                let active = |item: ItemId| world.ws.tabs_in(item).first().copied();
                let next = world.ws.next_tab(space.id, active(item)).unwrap();
                prop_assert_eq!(world.ws.previous_tab(space.id, active(next)), Some(item));
            }
        }
    }

    #[test]
    fn a_visible_row_is_an_item_of_the_space_and_the_active_tab_is_always_among_them(
        steps in steps(),
        active in index(),
    ) {
        let world = after(&steps);
        let tab = world.pick_tab(active);
        let row = world.ws.row_of(tab);
        for space in world.ws.spaces() {
            let all: BTreeSet<_> = world.ws.items_of(space.id).into_iter().collect();
            let rows = world.ws.visible_rows(space.id, Some(tab));
            let visible: BTreeSet<_> = rows.iter().map(|row| row.item).collect();
            prop_assert_eq!(visible.len(), rows.len());
            prop_assert!(visible.is_subset(&all));
            prop_assert_eq!(visible.contains(&row), all.contains(&row));
        }
    }
}
