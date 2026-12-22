//! Closing tabs, and getting them back.

use super::{PAGE, add_space, archive, items, open_as, pinned, today};
use solstice_application::features::splits::SplitCommand;
use solstice_application::features::tabs::TabCommand;
use solstice_application::features::toasts::{Message, Offer, ToastCommand};
use solstice_application::ports::engine::{EngineEvent, EngineRequest};
use solstice_application::{Core, Documents, Effect, Event};
use solstice_domain::ids::{ItemId, TabId};
use solstice_domain::page::Disposition;
use solstice_domain::workspace::{Destination, SplitSide};
use solstice_testkit::browser::{Browser, START, TestWords, boot_with};

fn close(browser: &mut Browser, item: impl Into<ItemId>) {
    browser.send(TabCommand::Close(item.into()));
}

fn open_three(browser: &mut Browser) -> [TabId; 3] {
    [
        "https://one.example/",
        "https://two.example/",
        "https://three.example/",
    ]
    .map(|url| browser.open(url))
}

fn split(browser: &mut Browser, target: TabId, tab: TabId) -> ItemId {
    let side = SplitSide::Right;
    browser.send(SplitCommand::With {
        target: target.into(),
        tab,
        side,
    });
    browser.state().workspace.row_of(tab)
}

#[test]
fn a_closed_tab_goes_to_the_archive_with_its_page() {
    let mut browser = Browser::new();
    let tab = browser.open(PAGE);
    close(&mut browser, tab);
    assert_eq!(archive(&browser), [tab]);
    assert_eq!(browser.engine().open_pages(), []);
    assert_eq!(browser.active_tab(), None);
}

#[test]
fn closing_a_tab_shows_the_one_used_before() {
    let mut browser = Browser::new();
    let [first, _, third] = open_three(&mut browser);
    browser.activate(first);
    browser.activate(third);
    close(&mut browser, third);
    assert_eq!(browser.active_tab(), Some(first));
}

#[test]
fn closing_a_tab_that_followed_no_other_shows_its_neighbour() {
    let mut browser = Browser::new();
    let [_, second, third] = open_three(&mut browser);
    // After a launch, no window remembers what was used before.
    let mut browser = browser.relaunch();
    close(&mut browser, third);
    assert_eq!(browser.active_tab(), Some(second));
}

#[test]
fn closing_a_tab_does_not_wake_a_kept_one_up() {
    let mut browser = Browser::new();
    let kept = browser.open(PAGE);
    browser.send(TabCommand::TogglePin(kept.into()));
    let last = browser.open("https://last.example/");
    let mut browser = browser.relaunch();
    close(&mut browser, last);
    assert_eq!(browser.active_tab(), None);
    assert_eq!(browser.engine().open_pages(), []);
}

#[test]
fn closing_a_tab_stays_in_the_space() {
    let mut browser = Browser::new();
    let home = browser.open(PAGE);
    let work = add_space(&mut browser, "Work", true);
    let tab = browser.open("https://work.example/");
    let to = Destination::Today {
        space: work,
        index: 0,
    };
    browser.send(TabCommand::Move {
        items: items([tab]),
        to,
    });
    browser.activate(home);
    browser.activate(tab);
    close(&mut browser, tab);
    assert_eq!(browser.window().space, work);
    assert_eq!(browser.active_tab(), None);
}

#[test]
fn closing_a_tab_in_the_background_changes_nothing_on_screen() {
    let mut browser = Browser::new();
    let [first, _, third] = open_three(&mut browser);
    close(&mut browser, first);
    assert_eq!(browser.active_tab(), Some(third));
    assert_eq!(archive(&browser), [first]);
}

#[test]
fn a_closed_pinned_tab_stays_unloaded_and_another_one_is_shown() {
    let mut browser = Browser::new();
    let other = browser.open("https://other.example/");
    let kept = browser.open(PAGE);
    browser.send(TabCommand::TogglePin(kept.into()));
    close(&mut browser, kept);
    assert_eq!(pinned(&browser), items([kept]));
    assert!(browser.engine().page(kept).is_none());
    assert_eq!(browser.active_tab(), Some(other));
    assert_eq!(archive(&browser), []);
}

#[test]
fn removing_a_favourite_sends_it_to_the_archive() {
    let mut browser = Browser::new();
    let tab = browser.open(PAGE);
    browser.send(TabCommand::ToggleFavorite(tab));
    browser.send(TabCommand::Remove(tab.into()));
    assert_eq!(archive(&browser), [tab]);
    assert!(browser.engine().page(tab).is_none());
}

#[test]
fn a_page_with_unsaved_changes_keeps_its_tab_until_the_user_agrees() {
    let mut browser = Browser::new();
    let tab = browser.open(PAGE);
    browser.leave_unsaved(tab);
    close(&mut browser, tab);
    assert_eq!(today(&browser), items([tab]));
    assert!(browser.state().page(tab).unwrap().closing);
    // The engine closes the page once the user agreed to lose what they typed.
    browser.report(EngineEvent::Closed { tab });
    assert_eq!(today(&browser), []);
    assert_eq!(archive(&browser), [tab]);
}

#[test]
fn a_page_with_unsaved_changes_closes_when_asked_twice() {
    let mut browser = Browser::new();
    let tab = browser.open(PAGE);
    browser.leave_unsaved(tab);
    close(&mut browser, tab);
    close(&mut browser, tab);
    assert_eq!(archive(&browser), [tab]);
}

#[test]
fn a_tab_that_objects_to_closing_comes_on_screen_with_its_question() {
    let mut browser = Browser::new();
    let [first, ..] = open_three(&mut browser);
    browser.leave_unsaved(first);
    close(&mut browser, first);
    assert_eq!(browser.active_tab(), Some(first));
}

#[test]
fn a_page_that_failed_to_load_closes_without_being_asked() {
    let mut browser = Browser::new();
    let tab = browser.open(PAGE);
    browser.leave_unsaved(tab);
    browser.report(EngineEvent::Crashed { tab });
    close(&mut browser, tab);
    assert_eq!(archive(&browser), [tab]);
    assert_eq!(browser.engine().open_pages(), []);
}

#[test]
fn closing_several_tabs_does_not_wait_for_their_pages() {
    let mut browser = Browser::new();
    let [first, second, third] = open_three(&mut browser);
    browser.leave_unsaved(first);
    browser.leave_unsaved(second);
    browser.send(TabCommand::CloseOthers(third.into()));
    assert_eq!(today(&browser), items([third]));
    assert_eq!(browser.engine().open_pages(), [third]);
}

#[test]
fn tabs_closed_together_come_back_in_order_with_undo() {
    let mut browser = Browser::new();
    let [_, _, third] = open_three(&mut browser);
    let before = today(&browser);
    browser.send(TabCommand::CloseBelow(third.into()));
    assert_eq!(today(&browser), items([third]));
    let toast = browser.window().toasts[0].clone();
    assert_eq!(toast.message, Message::TabsArchived(2));
    assert_eq!(toast.offer.as_ref().unwrap().0, Offer::Undo);
    browser.send(ToastCommand::Act(toast.id));
    let mut after = today(&browser);
    after.rotate_left(2);
    assert_eq!(after, before);
    assert_eq!(archive(&browser), []);
}

#[test]
fn closing_one_tab_offers_no_undo() {
    let mut browser = Browser::new();
    let [_, second, _] = open_three(&mut browser);
    browser.send(TabCommand::CloseBelow(second.into()));
    assert_eq!(archive(&browser).len(), 1);
    assert_eq!(browser.window().toasts, []);
}

#[test]
fn clearing_the_day_keeps_the_tab_on_screen_and_the_pinned_ones() {
    let mut browser = Browser::new();
    let [first, second, third] = open_three(&mut browser);
    browser.send(TabCommand::TogglePin(first.into()));
    browser.activate(second);
    browser.send(TabCommand::ClearToday);
    assert_eq!(today(&browser), items([second]));
    assert_eq!(pinned(&browser), items([first]));
    assert_eq!(archive(&browser), [third]);
}

#[test]
fn the_selected_rows_close_together() {
    let mut browser = Browser::new();
    let [first, second, third] = open_three(&mut browser);
    browser.arrange(|state| {
        let window = state.windows.values_mut().next().unwrap();
        window.sidebar.selection = items([second, third]).into_iter().collect();
    });
    browser.send(TabCommand::CloseSelection);
    assert_eq!(today(&browser), items([first]));
    assert_eq!(browser.active_tab(), Some(first));
    assert!(browser.window().sidebar.selection.is_empty());
}

#[test]
fn closing_a_split_closes_all_its_panes() {
    let mut browser = Browser::new();
    let [first, second, third] = open_three(&mut browser);
    let row = split(&mut browser, second, third);
    close(&mut browser, row);
    assert_eq!(today(&browser), items([first]));
    assert_eq!(browser.active_tab(), Some(first));
}

#[test]
fn closing_a_pane_leaves_the_other_one_on_screen() {
    let mut browser = Browser::new();
    let [first, second, third] = open_three(&mut browser);
    browser.activate(first);
    split(&mut browser, second, third);
    close(&mut browser, third);
    assert_eq!(browser.active_tab(), Some(second));
    assert_eq!(archive(&browser), [third]);
}

#[test]
fn a_closed_pane_of_a_pinned_split_becomes_a_pinned_tab_of_its_own() {
    let mut browser = Browser::new();
    let left = browser.open("https://left.example/");
    let right = browser.open("https://right.example/");
    let row = split(&mut browser, left, right);
    browser.send(TabCommand::TogglePin(row));
    close(&mut browser, right);
    assert_eq!(pinned(&browser), items([left, right]));
    assert_eq!(browser.active_tab(), Some(left));
    assert_eq!(browser.engine().open_pages(), [left]);
}

#[test]
fn a_closed_tab_can_be_reopened_and_is_shown() {
    let mut browser = Browser::new();
    let [_, second, third] = open_three(&mut browser);
    close(&mut browser, second);
    close(&mut browser, third);
    browser.send(TabCommand::ReopenClosed);
    assert_eq!(browser.active_tab(), Some(third));
    browser.send(TabCommand::ReopenClosed);
    assert_eq!(browser.active_tab(), Some(second));
    let page = browser.engine().page(second).unwrap();
    assert_eq!(page.url, "https://two.example/");
}

/// Chromium takes its time to close a page, and refuses two pages for the same tab.
#[test]
fn a_tab_reopened_while_its_page_closes_waits_for_it_to_be_gone() {
    let (mut core, _) = Core::new(boot_with(Documents::default()), Box::new(TestWords), START);
    let window = core.state().front_window().unwrap();
    let command = |command: TabCommand| Event::Command(window, command.into());
    let (url, disposition) = (PAGE.into(), Disposition::NewTab);
    core.handle(command(TabCommand::Open { url, disposition }), START);
    let tab = core
        .state()
        .active_tab(core.state().window(window).unwrap())
        .unwrap();
    let opens = |effects: &[Effect]| {
        let is_open =
            |effect: &Effect| matches!(effect, Effect::Engine(EngineRequest::Open { .. }));
        effects.iter().any(is_open)
    };
    core.handle(command(TabCommand::Unload(tab)), START);
    let effects = core.handle(command(TabCommand::Activate(tab.into())), START);
    assert!(!opens(&effects), "{effects:?}");
    let effects = core.handle(Event::Engine(EngineEvent::Closed { tab }), START);
    assert!(opens(&effects), "{effects:?}");
    assert!(core.state().page(tab).is_some());
}

#[test]
fn a_page_that_closes_itself_leaves_no_trace() {
    let mut browser = Browser::new();
    let opener = browser.open(PAGE);
    open_as(&mut browser, "https://popup.example/", Disposition::NewTab);
    let popup = browser.active_tab().unwrap();
    browser.load(popup, "https://popup.example/", "Sign in");
    browser.report(EngineEvent::ClosedByPage { tab: popup });
    assert_eq!(today(&browser), items([opener]));
    assert_eq!(archive(&browser), []);
    assert_eq!(browser.active_tab(), Some(opener));
}

#[test]
fn a_blank_tab_is_not_worth_archiving() {
    let mut browser = Browser::new();
    let blank = browser.open("about:blank");
    close(&mut browser, blank);
    assert_eq!(today(&browser), []);
    assert_eq!(archive(&browser), []);
}

#[test]
fn the_settings_and_the_library_are_not_worth_archiving_but_a_board_is() {
    let mut browser = Browser::new();
    for page in ["solstice://settings/privacy", "solstice://library/archive"] {
        let tab = browser.open(page);
        close(&mut browser, tab);
    }
    assert_eq!(archive(&browser), []);
    let board = browser.open("solstice://board/7");
    close(&mut browser, board);
    assert_eq!(archive(&browser), [board]);
}

#[test]
fn closing_a_tab_that_just_left_does_nothing() {
    let mut browser = Browser::new();
    let tab = browser.open(PAGE);
    close(&mut browser, tab);
    browser.take_effects();
    close(&mut browser, tab);
    browser.send(TabCommand::Remove(tab.into()));
    let window = browser.window_id();
    browser.handle(Event::Command(
        window,
        TabCommand::CloseOthers(tab.into()).into(),
    ));
    assert_eq!(browser.take_effects(), []);
    assert_eq!(browser.window().toasts, []);
}

#[test]
fn the_engine_is_asked_to_close_a_page_once() {
    let mut browser = Browser::new();
    let tab = browser.open(PAGE);
    browser.take_effects();
    close(&mut browser, tab);
    let requests: Vec<_> = browser
        .take_effects()
        .into_iter()
        .filter(|effect| matches!(effect, Effect::Engine(EngineRequest::Close { .. })))
        .collect();
    assert_eq!(requests, [Effect::Engine(EngineRequest::Close { tab })]);
}

#[test]
fn pinned_tabs_closed_together_leave_the_memory_and_stay_pinned() {
    let mut browser = Browser::new();
    let [first, second, third] = open_three(&mut browser);
    for tab in [first, second] {
        browser.send(TabCommand::TogglePin(tab.into()));
    }
    let window = browser.window_id();
    browser.arrange(|state| {
        let sidebar = &mut state.windows.get_mut(&window).unwrap().sidebar;
        sidebar.selection = [first.into(), second.into()].into_iter().collect();
    });
    browser.send(TabCommand::CloseSelection);
    assert_eq!(pinned(&browser).len(), 2);
    assert_eq!(browser.engine().open_pages(), [third]);
}
