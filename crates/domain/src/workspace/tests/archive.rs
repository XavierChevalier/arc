use super::*;
use crate::time::{DAY, HOUR};

#[test]
fn closing_a_tab_of_the_day_archives_it() {
    let mut world = World::new();
    let tab = world.tab(world.today());
    let closed = world.ws.close(tab, world.now).unwrap();
    assert_eq!(closed, Closed::Archived(vec![tab]));
    assert_eq!(world.ws.tab(tab), None);
    let entry = &world.ws.archive()[0];
    assert_eq!(entry.reason, ArchiveReason::Closed);
    assert_eq!((entry.space, entry.archived_at), (world.space, world.now));
}

#[test]
fn closing_a_kept_item_leaves_it_and_tells_which_pages_to_unload() {
    let mut world = World::new();
    let folder = world.folder(world.pinned());
    let tabs: [TabId; 2] = world.tabs(inside(folder));
    let closed = world.ws.close(folder, world.now).unwrap();
    assert_eq!(closed, Closed::Kept(tabs.to_vec()));
    assert_eq!(closed.tabs(), tabs);
    let favorite = world.tab(world.favorites());
    assert_eq!(
        world.ws.close(favorite, world.now),
        Ok(Closed::Kept(vec![favorite]))
    );
    assert_eq!(world.archived(), []);
}

#[test]
fn an_archived_favourite_is_filed_under_a_space_of_its_profile() {
    let mut world = World::new();
    let profile = world.other_profile();
    let space = world.other_space(profile);
    let favorite = world.tab(Destination::Favorites { profile, index: 0 });
    world
        .ws
        .archive_item(favorite, ArchiveReason::Closed, world.now)
        .unwrap();
    assert_eq!(world.ws.profile(profile).unwrap().favorites, []);
    assert_eq!(world.ws.archive()[0].space, space);
}

#[test]
fn a_restored_tab_returns_to_the_top_of_the_day_of_its_space() {
    let mut world = World::new();
    let shown = world.other_space(world.profile);
    let [a, b] = world.tabs(world.today());
    world.ws.close(b, world.now).unwrap();
    let now = world.later(DAY);
    assert_eq!(world.ws.restore(b, shown, now), Ok(world.space));
    assert_eq!(world.today_items(), items(&[b, a]));
    assert_eq!(world.ws.tab(b).unwrap().last_active_at, now);
    assert_eq!(
        world.ws.restore(b, shown, now),
        Err(WorkspaceError::NotArchived(b))
    );
}

#[test]
fn a_tab_whose_space_is_gone_is_restored_in_the_one_shown() {
    let mut world = World::new();
    let shown = world.other_space(world.profile);
    let tab = world.tab(world.pinned());
    world.ws.delete_space(world.space, world.now).unwrap();
    assert_eq!(
        world.ws.restore(tab, world.space, world.now),
        Err(WorkspaceError::UnknownSpace(world.space))
    );
    assert_eq!(world.ws.restore(tab, shown, world.now), Ok(shown));
    assert_eq!(world.home_of(tab), None);
}

#[test]
fn reopening_brings_back_the_last_tab_the_user_closed() {
    let mut world = World::new();
    let [idle, first, second] = world.tabs(world.today());
    world.ws.close(first, world.now).unwrap();
    world.ws.close(second, world.now).unwrap();
    let now = world.later(DAY);
    assert_eq!(world.ws.expire(&[], now), [idle]);
    let mut reopen = || world.ws.reopen_last_closed(world.space, now);
    assert_eq!(reopen(), Ok(Some(second)));
    assert_eq!(reopen(), Ok(Some(first)));
    assert_eq!(reopen(), Ok(None));
}

#[test]
fn the_archive_keeps_the_order_of_closing_even_if_the_clock_goes_back() {
    let mut world = World::new();
    let [first, second] = world.tabs(world.today());
    world.ws.close(first, world.now).unwrap();
    world.ws.close(second, Timestamp(5)).unwrap();
    assert_eq!(world.archived(), [second, first]);
}

#[test]
fn the_archive_forgets_its_oldest_tabs() {
    let mut world = World::new();
    let oldest = world.tab(world.today());
    world.ws.close(oldest, world.now).unwrap();
    for _ in 0..MAX_ARCHIVE {
        let tab = world.tab(world.today());
        world.ws.close(tab, world.now).unwrap();
    }
    assert_eq!(world.ws.archive().len(), MAX_ARCHIVE);
    assert!(!world.archived().contains(&oldest));
}

#[test]
fn an_archived_tab_can_be_forgotten_and_so_can_all() {
    let mut world = World::new();
    let tabs: [TabId; 3] = world.tabs(world.today());
    world.ws.clear_today(world.space, &[], world.now).unwrap();
    world.ws.remove_from_archive(tabs[1]).unwrap();
    assert_eq!(world.archived(), [tabs[0], tabs[2]]);
    assert_eq!(
        world.ws.remove_from_archive(tabs[1]),
        Err(WorkspaceError::NotArchived(tabs[1]))
    );
    world.ws.clear_archive();
    assert_eq!(world.archived(), []);
}

#[test]
fn clearing_the_day_can_spare_active_tabs_with_their_split() {
    let mut world = World::new();
    let pinned = world.tab(world.pinned());
    let [a, b, c, d, other] = world.tabs(world.today());
    let split = world.split(&[b, c]);
    let cleared = world
        .ws
        .clear_today(world.space, &items(&[c, other]), world.now)
        .unwrap();
    assert_eq!(cleared, [a, d]);
    assert_eq!(world.today_items(), [split.into(), other.into()]);
    assert_eq!(world.pinned_items(), items(&[pinned]));
    assert_eq!(world.ws.archive()[0].reason, ArchiveReason::Cleared);
}

#[test]
fn closing_the_others_leaves_the_row_of_the_item() {
    let mut world = World::new();
    let [a, b, c, d] = world.tabs(world.today());
    let split = world.split(&[a, b]);
    assert_eq!(world.ws.close_others(b, world.now), Ok(vec![c, d]));
    assert_eq!(world.today_items(), items(&[split]));
}

#[test]
fn closing_below_spares_the_item_and_what_is_above() {
    let mut world = World::new();
    let [a, b, c, d] = world.tabs(world.today());
    assert_eq!(world.ws.close_below(b, world.now), Ok(vec![c, d]));
    assert_eq!(world.today_items(), items(&[a, b]));
}

#[test]
fn closing_around_an_item_that_is_not_of_the_day_is_refused() {
    let mut world = World::new();
    let pinned = world.tab(world.pinned());
    world.tab(world.today());
    let refused = Err(WorkspaceError::NotInToday(pinned.into()));
    assert_eq!(world.ws.close_others(pinned, world.now), refused);
    assert_eq!(world.ws.close_below(pinned, world.now), refused);
}

#[test]
fn idle_tabs_of_the_day_expire_once_the_delay_of_their_profile_is_over() {
    let mut world = World::new();
    let work = world.other_profile();
    let space = world.other_space(work);
    let pinned = world.tab(world.pinned());
    let short = world.tab(world.today());
    let long = world.tab(Destination::Today { space, index: 0 });
    let end_of = |tab, delay| world.ws.tab(tab).unwrap().last_active_at.plus(delay);
    let (end_of_short, end_of_long) = (end_of(short, 12 * HOUR), end_of(long, DAY));

    assert_eq!(world.ws.expire(&[], end_of_short), []);
    assert_eq!(world.ws.expire(&[], end_of_short.plus(1)), [short]);
    assert_eq!(world.ws.expire(&[], end_of_long), []);
    assert_eq!(world.ws.expire(&[], end_of_long.plus(1)), [long]);
    assert!(world.ws.tab(pinned).is_some());
    assert_eq!(world.ws.archive()[0].reason, ArchiveReason::Expired);
}

#[test]
fn nothing_expires_in_a_profile_that_keeps_everything() {
    let mut world = World::new();
    world.tab(world.today());
    let update = ProfileUpdate {
        archive_after: Some(ArchiveAfter::Never),
        ..ProfileUpdate::default()
    };
    world.ws.update_profile(world.profile, update).unwrap();
    let now = world.later(900 * DAY);
    assert_eq!(world.ws.expire(&[], now), []);
}

#[test]
fn the_rows_that_would_expire_are_known_beforehand() {
    let mut world = World::new();
    let [active, left, right, idle] = world.tabs(world.today());
    let split = world.split(&[left, right]);
    let now = world.later(2 * DAY);
    let spared = [active.into()];
    assert_eq!(
        world.ws.idle_rows(&spared, now),
        [split.into(), idle.into()]
    );
    assert_eq!(world.ws.expire(&spared, now), [left, right, idle]);
    assert_eq!(world.ws.idle_rows(&spared, now), []);
}

#[test]
fn active_and_audible_tabs_never_expire() {
    let mut world = World::new();
    let [active, audible, other_pane, idle] = world.tabs(world.today());
    let split = world.split(&[audible, other_pane]);
    let now = world.later(2 * DAY);
    let spared = items(&[active, audible]);
    assert_eq!(world.ws.expire(&spared, now), [idle]);
    assert_eq!(world.today_items(), [active.into(), split.into()]);
}

#[test]
fn a_split_lives_as_long_as_its_most_recent_pane() {
    let mut world = World::new();
    let [a, b] = world.tabs(world.today());
    world.split(&[a, b]);
    let now = world.later(DAY);
    world.ws.touch(b, now).unwrap();
    assert_eq!(world.ws.expire(&[], now.plus(HOUR)), []);
    assert_eq!(world.ws.expire(&[], now.plus(DAY)), [a, b]);
}
