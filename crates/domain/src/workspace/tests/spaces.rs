use super::*;
use crate::theme::{Rgb, SpaceTheme};

#[test]
fn a_profile_is_added_after_the_others() {
    let mut world = World::new();
    let work = world.other_profile();
    let order: Vec<_> = world.ws.profiles().iter().map(|p| p.id).collect();
    assert_eq!(order, [world.profile, work]);
}

#[test]
fn a_name_loses_its_surrounding_blanks_and_cannot_be_blank() {
    let mut world = World::new();
    let mut rename = |name: &str| {
        let update = ProfileUpdate {
            name: Some(name.into()),
            ..ProfileUpdate::default()
        };
        world.ws.update_profile(world.profile, update)
    };
    assert_eq!(rename("  "), Err(WorkspaceError::BlankName));
    assert_eq!(rename(" Ada "), Ok(()));
    assert_eq!(world.ws.profiles()[0].name, "Ada");
}

#[test]
fn updating_a_profile_leaves_the_rest_alone() {
    let mut world = World::new();
    let update = ProfileUpdate {
        archive_after: Some(ArchiveAfter::Never),
        ..ProfileUpdate::default()
    };
    world.ws.update_profile(world.profile, update).unwrap();
    let profile = world.ws.profile(world.profile).unwrap();
    assert_eq!(profile.archive_after, ArchiveAfter::Never);
    assert_eq!(profile.name, "Personal");
}

#[test]
fn a_profile_in_use_cannot_be_deleted() {
    let mut world = World::new();
    assert_eq!(
        world.ws.delete_profile(world.profile, world.now),
        Err(WorkspaceError::ProfileInUse(world.profile))
    );
}

#[test]
fn deleting_a_profile_archives_its_favourites() {
    let mut world = World::new();
    let work = world.other_profile();
    let tab = world.tab(Destination::Favorites {
        profile: work,
        index: 0,
    });
    assert_eq!(world.ws.delete_profile(work, world.now), Ok(vec![tab]));
    assert_eq!(world.ws.profile(work), None);
    assert_eq!(world.archived(), [tab]);
    assert_eq!(world.ws.archive()[0].space, world.space);
}

#[test]
fn a_space_needs_an_existing_profile() {
    let mut world = World::new();
    let unknown = ProfileId(999);
    let new = NewSpace {
        name: "Work".into(),
        icon: "leaf".into(),
        theme: world.ws.spaces()[0].theme.clone(),
        profile: unknown,
    };
    assert_eq!(
        world.ws.create_space(&mut world.ids, new),
        Err(WorkspaceError::UnknownProfile(unknown))
    );
    let update = SpaceUpdate {
        profile: Some(unknown),
        ..SpaceUpdate::default()
    };
    assert_eq!(
        world.ws.update_space(world.space, update),
        Err(WorkspaceError::UnknownProfile(unknown))
    );
}

#[test]
fn updating_a_space_changes_what_is_given_only() {
    let mut world = World::new();
    let work = world.other_profile();
    let update = SpaceUpdate {
        icon: Some("rocket".into()),
        profile: Some(work),
        ..SpaceUpdate::default()
    };
    world.ws.update_space(world.space, update).unwrap();
    let space = world.ws.space(world.space).unwrap();
    assert_eq!((space.icon.as_str(), space.profile), ("rocket", work));
    assert_eq!(space.name, "Home");
    let update = SpaceUpdate {
        name: Some(" Garden ".into()),
        ..SpaceUpdate::default()
    };
    world.ws.update_space(world.space, update).unwrap();
    let space = world.ws.space(world.space).unwrap();
    assert_eq!((space.icon.as_str(), &*space.name), ("rocket", "Garden"));
}

#[test]
fn a_theme_that_cannot_be_painted_is_brought_back_within_bounds() {
    let mut world = World::new();
    let theme = SpaceTheme {
        colors: vec![Rgb::new(1, 2, 3); 7],
        intensity: 4.0,
        grain: f32::NAN,
        ..world.ws.spaces()[0].theme.clone()
    };
    let update = SpaceUpdate {
        theme: Some(theme),
        ..SpaceUpdate::default()
    };
    world.ws.update_space(world.space, update).unwrap();
    let theme = &world.ws.space(world.space).unwrap().theme;
    assert_eq!(theme.colors.len(), 3);
    assert!((theme.intensity - 1.0).abs() < f32::EPSILON);
    assert!((0.0..=1.0).contains(&theme.grain));
}

#[test]
fn spaces_are_reordered_with_an_index_counted_before_the_move() {
    let mut world = World::new();
    let first = world.space;
    let second = world.other_space(world.profile);
    let third = world.other_space(world.profile);
    let order = |world: &World| world.ws.spaces().iter().map(|s| s.id).collect::<Vec<_>>();

    world.ws.move_space(first, 2).unwrap();
    assert_eq!(order(&world), [second, first, third]);
    world.ws.move_space(third, 0).unwrap();
    assert_eq!(order(&world), [third, second, first]);
    world.ws.move_space(third, END).unwrap();
    assert_eq!(order(&world), [second, first, third]);
}

#[test]
fn profiles_can_be_reordered() {
    let mut world = World::new();
    let work = world.other_profile();
    world.ws.move_profile(work, 0).unwrap();
    assert_eq!(world.ws.profiles()[0].id, work);
}

#[test]
fn the_last_space_cannot_be_deleted() {
    let mut world = World::new();
    assert_eq!(
        world.ws.delete_space(world.space, world.now),
        Err(WorkspaceError::LastSpace)
    );
}

#[test]
fn deleting_a_space_archives_all_its_tabs() {
    let mut world = World::new();
    let other = world.other_space(world.profile);
    let folder = world.folder(world.pinned());
    let nested = world.tab(inside(folder));
    let pinned = world.tab(world.pinned());
    let today = world.tab(world.today());

    let archived = world.ws.delete_space(world.space, world.now).unwrap();
    assert_eq!(archived, [nested, pinned, today]);
    assert_eq!(world.archived(), archived);
    assert!(world.ws.space(world.space).is_none());
    assert!(world.ws.folder(folder).is_none());
    assert_eq!(world.ws.spaces()[0].id, other);
}
