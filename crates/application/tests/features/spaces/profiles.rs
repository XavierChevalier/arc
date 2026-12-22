//! Profiles.

use super::*;
use solstice_application::event::StorageEvent;
use solstice_application::features::library::LibraryCommand;
use solstice_application::internal_page::LibrarySection;
use solstice_application::ports::storage::HistoryPage;
use solstice_domain::library::HistoryEntry;

fn names(browser: &Browser) -> Vec<&str> {
    let profiles = browser.state().workspace.profiles().iter();
    profiles.map(|profile| profile.name.as_str()).collect()
}

#[test]
fn a_profile_is_created_with_the_delay_the_user_prefers() {
    let mut browser = Browser::new();
    browser.arrange(|state| state.settings.default_archive_after = ArchiveAfter::SevenDays);
    add_profile(&mut browser, "Work");
    assert_eq!(names(&browser), ["Personal", "Work"]);
    let work = &browser.state().workspace.profiles()[1];
    assert_eq!(work.archive_after, ArchiveAfter::SevenDays);
}

#[test]
fn a_profile_without_a_name_gets_one_nobody_has() {
    let mut browser = Browser::new();
    for _ in 0..3 {
        add_profile(&mut browser, " ");
    }
    assert_eq!(
        names(&browser),
        ["Personal", "NewProfile", "NewProfile 2", "NewProfile 3"]
    );
}

#[test]
fn a_profile_is_renamed_reordered_and_given_another_delay() {
    let mut browser = Browser::new();
    let work = add_profile(&mut browser, "Work");
    browser.send(ProfileCommand::Rename {
        profile: work,
        name: "Office".into(),
    });
    browser.send(ProfileCommand::SetArchiveAfter {
        profile: work,
        after: ArchiveAfter::Never,
    });
    browser.send(ProfileCommand::Move {
        profile: work,
        index: 0,
    });
    assert_eq!(names(&browser), ["Office", "Personal"]);
    let office = browser.state().workspace.profile(work).unwrap();
    assert_eq!(office.archive_after, ArchiveAfter::Never);
}

#[test]
fn a_blank_name_is_refused_with_an_explanation() {
    let mut browser = Browser::new();
    let work = add_profile(&mut browser, "Work");
    browser.send(ProfileCommand::Rename {
        profile: work,
        name: String::new(),
    });
    assert_eq!(names(&browser), ["Personal", "Work"]);
    assert_eq!(problems(&browser), [&Message::Problem(Problem::BlankName)]);
}

#[test]
fn a_profile_used_by_a_space_is_not_even_asked_about() {
    let mut browser = Browser::new();
    let personal = current(&browser).profile;
    browser.send(ProfileCommand::Delete(personal));
    assert_eq!(browser.window().overlay, None);
    assert_eq!(
        problems(&browser),
        [&Message::Problem(Problem::ProfileInUse)]
    );
}

#[test]
fn deleting_a_profile_forgets_all_that_was_done_under_it() {
    let mut browser = Browser::new();
    let personal = current(&browser).profile;
    let work = add_profile(&mut browser, "Work");
    let site = "https://example.com";
    browser.arrange(|state| {
        for profile in [personal, work] {
            let camera = PermissionKind::Camera;
            let allowed = PermissionDecision::Allow;
            state.grants.set(profile, site, camera, allowed).unwrap();
            state.never_save.add(profile, site);
            state.zooms.set(profile, site, 1.5);
        }
        state.settings.default_profile = Some(work);
    });
    browser.take_effects();

    browser.send(ProfileCommand::Delete(work));
    assert_eq!(names(&browser), ["Personal", "Work"]);
    browser.send(Command::Confirm(true));

    let state = browser.state();
    assert_eq!(state.workspace.profile(work), None);
    assert_eq!(state.grants.for_profile(work).count(), 0);
    assert_eq!(state.grants.for_profile(personal).count(), 1);
    assert!(!state.never_save.contains(work, site));
    assert!(state.never_save.contains(personal, site));
    assert!(!state.zooms.has_some_in(work));
    assert!(state.zooms.has_some_in(personal));
    assert_eq!(state.settings.default_profile, None);
    let effects = browser.take_effects();
    for expected in [
        Effect::Engine(EngineRequest::ClearData {
            profile: work,
            origin: None,
            cookies: true,
            cache: true,
        }),
        Effect::History(HistoryRequest::Delete {
            profile: work,
            what: HistoryDeletion::Everything,
        }),
        Effect::Vault(VaultRequest::DeleteProfile(work)),
    ] {
        assert!(effects.contains(&expected), "{expected:?}");
    }
}

#[test]
fn no_page_stays_in_a_deleted_profile() {
    let mut browser = Browser::new();
    let personal = current(&browser).profile;
    let work = add_profile(&mut browser, "Work");
    let favourite = browser.open("https://favourite.example/");
    browser.send(WindowCommand::NewMini);
    let mini = browser.window_id();
    let page = TabId(500);
    let now = browser.now();
    browser.arrange(|state| {
        let destination = Destination::Favorites {
            profile: work,
            index: 0,
        };
        state.workspace.move_item(favourite, destination).unwrap();
        let storage = StorageKind::Persistent(work);
        let live = LivePage::new(page, "https://mini.example/", storage, now);
        state.pages.insert(page, live);
        state.windows.get_mut(&mini).unwrap().mini_tab = Some(page);
    });

    browser.send(ProfileCommand::Delete(work));
    browser.send(Command::Confirm(true));
    assert_eq!(browser.engine().page(favourite), None);
    let refuge = browser.engine().page(page).unwrap().storage;
    assert_eq!(refuge, StorageKind::Persistent(personal));
}

#[test]
fn a_history_on_its_way_does_not_survive_its_profile() {
    let mut browser = Browser::new();
    let work = add_profile(&mut browser, "Work");
    browser.send(SpaceCommand::StartCreating);
    change_draft(&mut browser, |draft| draft.profile = work);
    browser.send(SpaceCommand::SaveDraft);
    browser.take_effects();
    browser.send(LibraryCommand::Open(LibrarySection::History));
    let effects = browser.take_effects().into_iter();
    let mut asks = effects.filter_map(|effect| match effect {
        Effect::History(HistoryRequest::Search { ask, .. }) => Some(ask),
        _ => None,
    });
    let ask = asks.next().unwrap();

    browser.send(SpaceCommand::Delete(browser.window().space));
    browser.send(Command::Confirm(true));
    browser.send(ProfileCommand::Delete(work));
    browser.send(Command::Confirm(true));
    let page = HistoryPage {
        entries: vec![HistoryEntry {
            id: 1,
            url: "https://secret.example/".into(),
            title: String::new(),
            favicon: None,
            profile: work,
            visited_at: browser.now(),
            visit_count: 1,
        }],
        next: None,
    };
    browser.storage(StorageEvent::HistoryFound { ask, page });
    assert_eq!(browser.state().library.history.entries, []);
}

#[test]
fn a_deleted_profile_leaves_the_pages_of_the_others_where_they_are() {
    let mut browser = Browser::new();
    let personal = current(&browser).profile;
    let work = add_profile(&mut browser, "Work");
    let other = add_profile(&mut browser, "Other");
    browser.send(WindowCommand::NewMini);
    let mini = browser.window_id();
    let (page, now) = (TabId(500), browser.now());
    browser.arrange(|state| {
        let storage = StorageKind::Persistent(other);
        let live = LivePage::new(page, "https://mini.example/", storage, now);
        state.pages.insert(page, live);
        state.windows.get_mut(&mini).unwrap().mini_tab = Some(page);
    });
    browser.send(ProfileCommand::Delete(work));
    browser.send(Command::Confirm(true));
    let kept = browser.engine().page(page).unwrap().storage;
    assert_ne!(personal, other);
    assert_eq!(kept, StorageKind::Persistent(other));
}
