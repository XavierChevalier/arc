//! The sidebar itself: shown or hidden, its width, rows being renamed, rows selected together.

#![allow(clippy::unwrap_used, reason = "a helper that fails fails its test")]

use proptest::prelude::*;
use solstice_application::Command;
use solstice_application::features::folders::FolderCommand;
use solstice_application::features::sidebar::{Renaming, SidebarCommand};
use solstice_application::features::spaces::SpaceCommand;
use solstice_application::features::tabs::TabCommand;
use solstice_application::features::windows::WindowCommand;
use solstice_domain::ids::{FolderId, ItemId, TabId};
use solstice_domain::layout::{SIDEBAR_MAX_WIDTH, SIDEBAR_MIN_WIDTH};
use solstice_domain::workspace::Destination;
use solstice_testkit::browser::Browser;
use std::collections::BTreeSet;

/// Three tabs of the day, from top to bottom; the first one is on screen.
fn three_tabs() -> (Browser, [TabId; 3]) {
    let mut browser = Browser::new();
    let last = browser.open("https://three.example/");
    let middle = browser.open("https://two.example/");
    let first = browser.open("https://one.example/");
    (browser, [first, middle, last])
}

fn selection(browser: &Browser) -> Vec<ItemId> {
    browser.window().sidebar.selection.iter().copied().collect()
}

fn items<const N: usize>(tabs: [TabId; N]) -> Vec<ItemId> {
    BTreeSet::from(tabs.map(ItemId::from)).into_iter().collect()
}

fn is_visible(browser: &Browser) -> bool {
    browser.state().layout(browser.window()).sidebar.is_some()
}

#[test]
fn the_sidebar_gives_its_room_to_the_page_and_takes_it_back() {
    let mut browser = Browser::new();
    let card = browser.state().layout(browser.window()).card;
    browser.send(SidebarCommand::Toggle);
    assert!(!is_visible(&browser));
    let wider = browser.state().layout(browser.window()).card;
    assert!(wider.width > card.width);
    browser.send(SidebarCommand::Toggle);
    assert_eq!(browser.state().layout(browser.window()).card, card);
}

#[test]
fn a_hidden_sidebar_floats_over_the_page_while_the_pointer_is_at_the_edge() {
    let mut browser = Browser::new();
    browser.send(SidebarCommand::Toggle);
    let card = browser.state().layout(browser.window()).card;
    browser.send(SidebarCommand::Peek(true));
    assert!(is_visible(&browser));
    assert_eq!(browser.state().layout(browser.window()).card, card);
    browser.send(SidebarCommand::Peek(false));
    assert!(!is_visible(&browser));
}

#[test]
fn showing_the_sidebar_for_good_ends_the_peek() {
    let mut browser = Browser::new();
    browser.send(SidebarCommand::Toggle);
    browser.send(SidebarCommand::Peek(true));
    browser.send(SidebarCommand::Toggle);
    browser.send(SidebarCommand::Toggle);
    assert!(!is_visible(&browser));
}

#[test]
fn a_mini_window_has_no_sidebar() {
    let mut browser = Browser::new();
    browser.send(WindowCommand::NewMini);
    let before = browser.window().sidebar.clone();
    browser.send(SidebarCommand::Toggle);
    browser.send(SidebarCommand::Peek(true));
    assert_eq!(browser.window().sidebar, before);
}

#[test]
fn a_row_can_be_renamed_and_the_field_closes_with_the_new_name() {
    let (mut browser, [first, ..]) = three_tabs();
    let renaming = Renaming::Item(first.into());
    browser.send(SidebarCommand::StartRenaming(renaming));
    assert_eq!(browser.window().sidebar.renaming, Some(renaming));
    browser.send(TabCommand::Rename {
        item: first.into(),
        name: "Mine".into(),
    });
    assert_eq!(browser.window().sidebar.renaming, None);
}

#[test]
fn a_hidden_sidebar_stays_in_sight_while_something_in_it_is_renamed() {
    let (mut browser, [first, ..]) = three_tabs();
    browser.send(SidebarCommand::Toggle);
    browser.send(SidebarCommand::StartRenaming(Renaming::Item(first.into())));
    browser.send(SidebarCommand::Peek(false));
    assert!(is_visible(&browser));
    browser.send(SidebarCommand::StopRenaming);
    assert!(!is_visible(&browser));
}

#[test]
fn only_what_is_there_can_be_renamed() {
    let mut browser = Browser::new();
    for missing in [
        Renaming::Item(TabId(999).into()),
        Renaming::Space(999.into()),
    ] {
        browser.send(SidebarCommand::StartRenaming(missing));
        assert_eq!(browser.window().sidebar.renaming, None);
    }
}

#[test]
fn the_space_of_a_private_window_keeps_its_name() {
    let mut browser = Browser::new();
    browser.send(WindowCommand::NewPrivate);
    let space = browser.window().space;
    browser.send(SidebarCommand::StartRenaming(Renaming::Space(space)));
    assert_eq!(browser.window().sidebar.renaming, None);
}

#[test]
fn renaming_ends_when_the_row_leaves() {
    let (mut browser, [_, middle, _]) = three_tabs();
    browser.send(SidebarCommand::StartRenaming(Renaming::Item(middle.into())));
    browser.arrange(|state| {
        state.workspace.remove(middle).unwrap();
    });
    browser.advance(0);
    assert_eq!(browser.window().sidebar.renaming, None);
}

#[test]
fn rows_join_and_leave_the_selection_one_by_one() {
    let (mut browser, [first, middle, last]) = three_tabs();
    browser.send(SidebarCommand::ToggleSelected(first.into()));
    browser.send(SidebarCommand::ToggleSelected(last.into()));
    assert_eq!(selection(&browser), items([first, last]));
    browser.send(SidebarCommand::ToggleSelected(first.into()));
    browser.send(SidebarCommand::ToggleSelected(middle.into()));
    assert_eq!(selection(&browser), items([middle, last]));
    browser.send(SidebarCommand::ClearSelection);
    assert_eq!(selection(&browser), []);
}

#[test]
fn a_range_goes_from_the_last_row_selected_in_either_direction() {
    let (mut browser, [first, middle, last]) = three_tabs();
    browser.send(SidebarCommand::ToggleSelected(middle.into()));
    browser.send(SidebarCommand::SelectTo(last.into()));
    assert_eq!(selection(&browser), items([middle, last]));
    browser.send(SidebarCommand::SelectTo(first.into()));
    assert_eq!(selection(&browser), items([first, middle]));
}

#[test]
fn without_a_selection_a_range_starts_from_the_row_on_screen() {
    let (mut browser, [first, middle, _]) = three_tabs();
    browser.send(SidebarCommand::SelectTo(middle.into()));
    assert_eq!(selection(&browser), items([first, middle]));
}

#[test]
fn a_range_skips_what_a_collapsed_folder_hides() {
    let (mut browser, [first, middle, last]) = three_tabs();
    let folder = folder_with(&mut browser, middle);
    browser.send(FolderCommand::Toggle(folder));
    browser.send(SidebarCommand::ToggleSelected(folder.into()));
    browser.send(SidebarCommand::SelectTo(last.into()));
    let expected = BTreeSet::from([folder.into(), first.into(), last.into()]);
    assert_eq!(browser.window().sidebar.selection, expected);
}

fn folder_with(browser: &mut Browser, tab: TabId) -> FolderId {
    let space = browser.window().space;
    browser.send(FolderCommand::Create { space });
    browser.send(SidebarCommand::StopRenaming);
    let folder = browser.state().workspace.folders().next().unwrap().id;
    browser.arrange(|state| {
        let destination = Destination::Folder { folder, index: 0 };
        state.workspace.move_item(tab, destination).unwrap();
    });
    folder
}

#[test]
fn showing_another_tab_clears_the_selection() {
    let (mut browser, [first, middle, last]) = three_tabs();
    browser.send(SidebarCommand::ToggleSelected(first.into()));
    browser.send(SidebarCommand::ToggleSelected(middle.into()));
    browser.activate(last);
    assert_eq!(selection(&browser), []);
}

#[test]
fn choosing_the_tab_on_screen_again_clears_the_selection_too() {
    let (mut browser, [first, middle, _]) = three_tabs();
    browser.send(SidebarCommand::ToggleSelected(middle.into()));
    browser.activate(first);
    assert_eq!(selection(&browser), []);
}

#[test]
fn a_new_tab_clears_the_selection() {
    let (mut browser, [_, middle, _]) = three_tabs();
    browser.send(SidebarCommand::ToggleSelected(middle.into()));
    browser.open("https://four.example/");
    assert_eq!(selection(&browser), []);
}

#[test]
fn a_row_that_leaves_the_sidebar_leaves_the_selection() {
    let (mut browser, [_, middle, last]) = three_tabs();
    browser.send(SidebarCommand::ToggleSelected(middle.into()));
    browser.send(SidebarCommand::ToggleSelected(last.into()));
    browser.arrange(|state| {
        state.workspace.remove(middle).unwrap();
    });
    browser.advance(0);
    assert_eq!(selection(&browser), items([last]));
}

#[test]
fn the_selection_belongs_to_the_space_on_screen() {
    let (mut browser, [_, middle, _]) = three_tabs();
    browser.send(SidebarCommand::ToggleSelected(middle.into()));
    browser.send(SpaceCommand::StartCreating);
    browser.send(SpaceCommand::SaveDraft);
    browser.send(SpaceCommand::Previous);
    assert_eq!(selection(&browser), []);
}

#[test]
fn rows_can_be_selected_again_after_a_selection_was_abandoned() {
    let ways: [fn(TabId) -> Command; 3] = [
        |_| Command::Dismiss,
        |row| SidebarCommand::ToggleSelected(row.into()).into(),
        |_| TabCommand::CloseSelection.into(),
    ];
    for abandon in ways {
        let (mut browser, [first, middle, last]) = three_tabs();
        browser.send(SidebarCommand::ToggleSelected(last.into()));
        browser.send(abandon(last));
        assert_eq!(selection(&browser), []);
        // Another tab comes on screen without being chosen in the sidebar.
        browser.send(TabCommand::Close(first.into()));
        browser.send(SidebarCommand::ToggleSelected(middle.into()));
        assert_eq!(selection(&browser), items([middle]));
    }
}

proptest! {
    #[test]
    fn the_width_stays_readable_whatever_is_asked(widths in proptest::collection::vec(any::<f32>(), 1..6)) {
        let mut browser = Browser::new();
        for width in widths {
            browser.send(SidebarCommand::SetWidth(width));
            let kept = browser.window().sidebar.width;
            prop_assert!((SIDEBAR_MIN_WIDTH..=SIDEBAR_MAX_WIDTH).contains(&kept));
            if (SIDEBAR_MIN_WIDTH..=SIDEBAR_MAX_WIDTH).contains(&width) {
                prop_assert!((kept - width).abs() < f32::EPSILON);
            }
        }
    }
}

#[test]
fn a_range_does_not_start_from_a_selection_that_was_given_up() {
    let (mut browser, [first, middle, last]) = three_tabs();
    browser.send(SidebarCommand::ToggleSelected(last.into()));
    browser.send(SidebarCommand::ClearSelection);
    browser.send(SidebarCommand::SelectTo(middle.into()));
    assert_eq!(selection(&browser), items([first, middle]));
}
