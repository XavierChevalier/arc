//! What closed together comes back as it was.

use super::{PAGE, archive, items, pinned, today};
use solstice_application::features::folders::FolderCommand;
use solstice_application::features::splits::SplitCommand;
use solstice_application::features::tabs::TabCommand;
use solstice_application::features::toasts::{Offer, ToastCommand};
use solstice_domain::ids::{ItemId, TabId};
use solstice_domain::workspace::SplitSide;
use solstice_testkit::browser::Browser;

/// Answers the message that just came.
fn undo(browser: &mut Browser) {
    let toast = browser.window().toasts.last().unwrap().clone();
    assert_eq!(toast.offer.unwrap().0, Offer::Undo);
    browser.send(ToastCommand::Act(toast.id));
}

/// Two tabs side by side, whose size and name the user chose.
fn arranged_split(browser: &mut Browser) -> ItemId {
    let left = browser.open("https://left.example/");
    let right = browser.open("https://right.example/");
    browser.send(SplitCommand::With {
        target: left.into(),
        tab: right,
        side: SplitSide::Bottom,
    });
    let split = browser.state().workspace.split_of(left).unwrap().id;
    browser.send(SplitCommand::ResizeDivider {
        split,
        divider: 0,
        position: 0.7,
    });
    let (item, name) = (split.into(), "Trip".into());
    browser.send(TabCommand::Rename { item, name });
    item
}

fn home_of(browser: &Browser, tab: TabId) -> Option<&str> {
    let tab = browser.state().workspace.tab(tab).unwrap();
    tab.home_url.as_deref()
}

#[test]
fn a_closed_split_comes_back_in_its_place_with_its_shape() {
    let mut browser = Browser::new();
    browser.open("https://below.example/");
    let split = arranged_split(&mut browser);
    browser.open(PAGE);
    let rows = today(&browser);
    let shapes = |browser: &Browser| -> Vec<_> {
        let splits = browser.state().workspace.splits();
        splits.cloned().collect()
    };
    let before = shapes(&browser);
    browser.send(TabCommand::Close(split));
    assert_eq!(shapes(&browser), []);
    undo(&mut browser);
    assert_eq!(today(&browser), rows);
    assert_eq!(shapes(&browser), before);
}

#[test]
fn a_removed_pinned_split_comes_back_pinned_with_its_homes() {
    let mut browser = Browser::new();
    let split = arranged_split(&mut browser);
    browser.send(TabCommand::TogglePin(split));
    let tab = browser.active_tab().unwrap();
    browser.load(tab, "https://right.example/elsewhere", "");
    browser.send(TabCommand::Remove(split));
    assert_eq!(pinned(&browser), []);
    undo(&mut browser);
    assert_eq!(pinned(&browser), [split]);
    assert_eq!(today(&browser), []);
    assert_eq!(home_of(&browser, tab), Some("https://right.example/"));
}

#[test]
fn a_removed_folder_comes_back_with_what_it_held() {
    let mut browser = Browser::new();
    let tabs = [1, 2].map(|n| browser.open(&format!("https://{n}.example/")));
    browser.send(FolderCommand::Wrap(items(tabs)));
    let rows = pinned(&browser);
    let held = |browser: &Browser| browser.state().workspace.tabs_in(rows[0]);
    let before = held(&browser);
    assert_eq!(before.len(), 2);
    browser.send(TabCommand::Remove(rows[0]));
    undo(&mut browser);
    assert_eq!(pinned(&browser), rows);
    assert_eq!(held(&browser), before);
}

#[test]
fn undoing_leaves_a_tab_that_came_back_since_where_the_user_put_it() {
    let mut browser = Browser::new();
    let split = arranged_split(&mut browser);
    let [left, right] = browser.state().workspace.tabs_in(split)[..] else {
        panic!("a split of two");
    };
    browser.send(TabCommand::Close(split));
    browser.send(TabCommand::ReopenClosed);
    let reopened = browser.active_tab().unwrap();
    assert_eq!(reopened, left);
    browser.send(TabCommand::TogglePin(reopened.into()));
    undo(&mut browser);
    assert_eq!(pinned(&browser), items([reopened]));
    assert_eq!(today(&browser), items([right]));
    assert_eq!(archive(&browser), []);
}

#[test]
fn undoing_a_sort_leaves_what_moved_since_where_the_user_put_it() {
    let mut browser = Browser::new();
    let [first, alone, second, news] = [
        "https://docs.rs/one",
        "https://alone.example/",
        "https://docs.rs/two",
        "https://news.example/",
    ]
    .map(|url| browser.open(url));
    browser.send(TabCommand::SortBySite);
    assert_eq!(today(&browser), items([second, first, news, alone]));
    browser.send(TabCommand::TogglePin(alone.into()));
    let new = browser.open(PAGE);
    undo(&mut browser);
    assert_eq!(pinned(&browser), items([alone]));
    assert_eq!(today(&browser), items([new, news, second, first]));
}
