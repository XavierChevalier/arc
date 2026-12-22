//! Moving, pinning, copying and sorting rows.

use super::{PAGE, add_space, items, pinned, today};
use solstice_application::features::folders::FolderCommand;
use solstice_application::features::tabs::TabCommand;
use solstice_application::features::toasts::{Message, Offer, Problem, ToastCommand};
use solstice_domain::ids::{FolderId, ItemId, TabId};
use solstice_domain::workspace::{Destination, MAX_FAVORITES};
use solstice_testkit::browser::Browser;

fn favorites(browser: &Browser) -> Vec<TabId> {
    browser.state().workspace.profiles()[0].favorites.clone()
}

#[test]
fn pinning_a_tab_takes_it_out_of_the_day_and_back() {
    let mut browser = Browser::new();
    let tab = browser.open(PAGE);
    browser.send(TabCommand::TogglePin(tab.into()));
    assert_eq!((pinned(&browser), today(&browser)), (items([tab]), vec![]));
    browser.send(TabCommand::TogglePin(tab.into()));
    assert_eq!((pinned(&browser), today(&browser)), (vec![], items([tab])));
}

#[test]
fn a_tab_that_becomes_a_favourite_does_not_load_again() {
    let mut browser = Browser::new();
    let tab = browser.open(PAGE);
    browser.take_effects();
    browser.send(TabCommand::ToggleFavorite(tab));
    assert_eq!(favorites(&browser), [tab]);
    assert_eq!(browser.active_tab(), Some(tab));
    let effects = format!("{:?}", browser.take_effects());
    assert!(
        !effects.contains("Open") && !effects.contains("Close"),
        "{effects}"
    );
}

#[test]
fn one_favourite_too_many_is_explained() {
    let mut browser = Browser::new();
    for _ in 0..=MAX_FAVORITES {
        let tab = browser.open(PAGE);
        browser.send(TabCommand::ToggleFavorite(tab));
    }
    assert_eq!(favorites(&browser).len(), MAX_FAVORITES);
    let full = Message::Problem(Problem::FavoritesFull);
    assert_eq!(browser.window().toasts[0].message, full);
}

#[test]
fn a_copy_goes_below_the_original_and_is_shown() {
    let mut browser = Browser::new();
    let below = browser.open("https://below.example/");
    let tab = browser.open_titled(PAGE, "Example");
    browser.send(TabCommand::Duplicate(tab.into()));
    let copy = browser.active_tab().unwrap();
    assert_eq!(today(&browser), items([tab, copy, below]));
    assert_eq!(browser.engine().page(copy).unwrap().url, PAGE);
    assert_eq!(
        browser.state().workspace.tab(copy).unwrap().title,
        "Example"
    );
}

#[test]
fn several_rows_move_together_in_order() {
    let mut browser = Browser::new();
    let [a, b, c, d] = [1, 2, 3, 4].map(|n| browser.open(&format!("https://{n}.example/")));
    assert_eq!(today(&browser), items([d, c, b, a]));
    let space = browser.window().space;
    let to = Destination::Today { space, index: 4 };
    browser.send(TabCommand::Move {
        items: items([d, b]),
        to,
    });
    assert_eq!(today(&browser), items([c, a, d, b]));
}

#[test]
fn a_folder_carries_the_selected_rows_it_holds() {
    let mut browser = Browser::new();
    let inside = browser.open("https://inside.example/");
    let beside = browser.open("https://beside.example/");
    let space = browser.window().space;
    let mut folder = None;
    browser.arrange(|state| {
        let mut ids = solstice_domain::ids::IdSequence::default();
        ids.skip_past(900);
        let top = Destination::Pinned { space, index: 0 };
        let all = &mut *state.workspace;
        folder = Some(all.create_folder(&mut ids, "Trip", top).unwrap());
        let destination = Destination::Folder {
            folder: folder.unwrap(),
            index: 0,
        };
        all.move_item(inside, destination).unwrap();
        all.move_item(beside, Destination::Pinned { space, index: 0 })
            .unwrap();
    });
    let folder = ItemId::from(folder.unwrap());
    let to = Destination::Pinned { space, index: 0 };
    let both = vec![folder, inside.into()];
    browser.send(TabCommand::Move { items: both, to });
    assert_eq!(pinned(&browser), [folder, beside.into()]);
    assert_eq!(browser.state().workspace.tabs_in(folder), [inside]);
}

#[test]
fn a_tab_sent_to_another_space_waits_there_and_the_window_stays() {
    let mut browser = Browser::new();
    let home = browser.window().space;
    let other = browser.open("https://other.example/");
    let tab = browser.open(PAGE);
    let work = add_space(&mut browser, "Work", true);
    browser.send(TabCommand::MoveToSpace {
        items: items([tab]),
        space: work,
    });
    assert_eq!(browser.window().space, home);
    assert_eq!(browser.active_tab(), Some(other));
    assert_eq!(
        browser.state().workspace.space(work).unwrap().today,
        items([tab])
    );
    assert_eq!(browser.window().active.get(&work), Some(&tab));
    let page = browser.engine().page(tab).unwrap();
    assert!(!page.visible);
}

#[test]
fn a_pinned_tab_sent_to_another_space_is_still_pinned() {
    let mut browser = Browser::new();
    let tab = browser.open(PAGE);
    browser.send(TabCommand::TogglePin(tab.into()));
    let work = add_space(&mut browser, "Work", true);
    browser.send(TabCommand::MoveToSpace {
        items: items([tab]),
        space: work,
    });
    assert_eq!(
        browser.state().workspace.space(work).unwrap().pinned,
        items([tab])
    );
}

#[test]
fn a_tab_that_changes_profile_loads_again_in_the_new_storage() {
    let mut browser = Browser::new();
    browser.open("https://other.example/");
    let tab = browser.open_titled(PAGE, "Example");
    let before = browser.engine().page(tab).unwrap().storage;
    let work = add_space(&mut browser, "Work", false);
    browser.send(TabCommand::MoveToSpace {
        items: items([tab]),
        space: work,
    });
    let page = browser.engine().page(tab).unwrap();
    assert_ne!(page.storage, before);
    assert_eq!(page.url, PAGE);
    assert_eq!(browser.state().workspace.tab(tab).unwrap().title, "Example");
}

#[test]
fn a_tab_that_keeps_its_profile_does_not_load_again() {
    let mut browser = Browser::new();
    let tab = browser.open(PAGE);
    let work = add_space(&mut browser, "Work", true);
    browser.take_effects();
    browser.send(TabCommand::MoveToSpace {
        items: items([tab]),
        space: work,
    });
    let effects = format!("{:?}", browser.take_effects());
    assert!(
        !effects.contains("Open") && !effects.contains("Close"),
        "{effects}"
    );
}

#[test]
fn sorting_puts_the_tabs_of_a_site_together() {
    let mut browser = Browser::new();
    let alone = browser.open("https://alone.example/");
    let first = browser.open("https://docs.rs/one");
    let second = browser.open("https://news.example/a");
    let third = browser.open("https://docs.rs/two");
    let fourth = browser.open("https://news.example/b");
    browser.send(TabCommand::SortBySite);
    assert_eq!(
        today(&browser),
        items([fourth, second, third, first, alone])
    );
}

#[test]
fn a_sort_can_be_undone() {
    let mut browser = Browser::new();
    for page in [
        "https://docs.rs/one",
        "https://alone.example/",
        "https://docs.rs/two",
    ] {
        browser.open(page);
    }
    let before = today(&browser);
    browser.send(TabCommand::SortBySite);
    assert_ne!(today(&browser), before);
    let toast = browser.window().toasts[0].clone();
    assert_eq!(toast.message, Message::TabsSorted);
    assert_eq!(toast.offer.unwrap().0, Offer::Undo);
    browser.send(ToastCommand::Act(toast.id));
    assert_eq!(today(&browser), before);
}

#[test]
fn sorting_what_is_sorted_says_nothing() {
    let mut browser = Browser::new();
    browser.open(PAGE);
    browser.open("https://example.org/");
    browser.take_effects();
    browser.send(TabCommand::SortBySite);
    assert_eq!(browser.window().toasts, []);
    assert_eq!(browser.take_effects(), []);
}

fn folder_of(browser: &Browser) -> FolderId {
    let mut folders = pinned(browser).into_iter().filter_map(|row| match row {
        ItemId::Folder(folder) => Some(folder),
        _ => None,
    });
    folders.next().expect("a folder")
}

#[test]
fn a_row_goes_through_an_open_folder_one_step_at_a_time() {
    let mut browser = Browser::new();
    let [inside, moving] = [PAGE, "https://moving.example/"].map(|url| browser.open(url));
    browser.send(TabCommand::TogglePin(inside.into()));
    browser.send(FolderCommand::Wrap(vec![inside.into()]));
    browser.send(TabCommand::TogglePin(moving.into()));
    let folder = folder_of(&browser);
    let first = Destination::Pinned {
        space: browser.window().space,
        index: 0,
    };
    let items = vec![moving.into()];
    browser.send(TabCommand::Move { items, to: first });
    let rows = |browser: &Browser| {
        let workspace = &browser.state().workspace;
        let children = workspace.folder(folder).unwrap().children.clone();
        (pinned(browser), children)
    };
    let [tab, other, folder_row] = [moving.into(), inside.into(), ItemId::from(folder)];
    let places = [
        (vec![tab, folder_row], vec![other]),
        (vec![folder_row], vec![tab, other]),
        (vec![folder_row], vec![other, tab]),
        (vec![folder_row, tab], vec![other]),
    ];
    for expected in &places {
        assert_eq!(&rows(&browser), expected);
        let item = tab;
        browser.send(TabCommand::Step { item, down: true });
    }
    // The last step went nowhere: a section ends there.
    for expected in places.iter().rev() {
        assert_eq!(&rows(&browser), expected);
        let item = tab;
        browser.send(TabCommand::Step { item, down: false });
    }
}

#[test]
fn a_row_goes_past_a_closed_folder() {
    let mut browser = Browser::new();
    let [inside, moving] = [PAGE, "https://moving.example/"].map(|url| browser.open(url));
    browser.send(TabCommand::TogglePin(inside.into()));
    browser.send(FolderCommand::Wrap(vec![inside.into()]));
    browser.send(TabCommand::TogglePin(moving.into()));
    let folder = folder_of(&browser);
    browser.send(FolderCommand::Toggle(folder));
    let before = pinned(&browser);
    let down = before[0] == moving.into();
    let item = moving.into();
    browser.send(TabCommand::Step { item, down });
    let after: Vec<_> = before.into_iter().rev().collect();
    assert_eq!(pinned(&browser), after);
}
