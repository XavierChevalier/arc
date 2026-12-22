//! Going through recent tabs while a key is held.

use solstice_application::features::actions::is_available;
use solstice_application::features::splits::SplitCommand;
use solstice_application::features::switcher::SwitcherCommand;
use solstice_application::features::tabs::TabCommand;
use solstice_application::features::windows::WindowCommand;
use solstice_domain::ids::TabId;
use solstice_domain::shortcuts::ids;
use solstice_domain::workspace::SplitSide;
use solstice_testkit::browser::Browser;

fn open_three(browser: &mut Browser) -> [TabId; 3] {
    [1, 2, 3].map(|n| browser.open(&format!("https://{n}.example/")))
}

fn selected(browser: &Browser) -> Option<TabId> {
    let switcher = browser.window().switcher()?;
    switcher.tabs.get(switcher.selected).copied()
}

#[test]
fn the_switcher_opens_on_the_previous_tab_the_most_recent_first() {
    let mut browser = Browser::new();
    let [first, second, third] = open_three(&mut browser);
    browser.activate(first);
    browser.send(SwitcherCommand::Next);
    let tabs = &browser.window().switcher().unwrap().tabs;
    assert_eq!(*tabs, [first, third, second]);
    assert_eq!(selected(&browser), Some(third));
    assert_eq!(browser.active_tab(), Some(first));
}

#[test]
fn releasing_the_key_shows_the_selected_tab() {
    let mut browser = Browser::new();
    let [_, second, _] = open_three(&mut browser);
    browser.send(SwitcherCommand::Next);
    browser.send(SwitcherCommand::Commit);
    assert_eq!(browser.active_tab(), Some(second));
    assert_eq!(browser.window().overlay, None);
}

#[test]
fn the_selection_goes_around_in_both_directions() {
    let mut browser = Browser::new();
    let [first, second, third] = open_three(&mut browser);
    let mut seen = Vec::new();
    for _ in 0..3 {
        browser.send(SwitcherCommand::Next);
        seen.push(selected(&browser).unwrap());
    }
    assert_eq!(seen, [second, first, third]);
    browser.send(SwitcherCommand::Previous);
    assert_eq!(selected(&browser), Some(first));
}

#[test]
fn going_backwards_first_starts_with_the_oldest() {
    let mut browser = Browser::new();
    let [first, ..] = open_three(&mut browser);
    browser.send(SwitcherCommand::Previous);
    assert_eq!(selected(&browser), Some(first));
}

#[test]
fn a_tab_can_be_picked_in_the_switcher() {
    let mut browser = Browser::new();
    let [first, ..] = open_three(&mut browser);
    browser.send(SwitcherCommand::Next);
    browser.send(SwitcherCommand::Choose(first));
    assert_eq!(browser.active_tab(), Some(first));
    assert_eq!(browser.window().overlay, None);
}

#[test]
fn cancelling_stays_on_the_same_tab() {
    let mut browser = Browser::new();
    let [_, _, third] = open_three(&mut browser);
    browser.send(SwitcherCommand::Next);
    browser.send(SwitcherCommand::Cancel);
    assert_eq!(browser.active_tab(), Some(third));
    assert_eq!(browser.window().overlay, None);
}

#[test]
fn with_one_tab_nothing_opens() {
    let mut browser = Browser::new();
    browser.open("https://example.com/");
    browser.send(SwitcherCommand::Next);
    assert_eq!(browser.window().overlay, None);
    browser.send(SwitcherCommand::Commit);
    assert!(browser.active_tab().is_some());
}

#[test]
fn a_split_counts_as_one() {
    let mut browser = Browser::new();
    let [first, second, third] = open_three(&mut browser);
    let (target, side) = (second.into(), SplitSide::Right);
    browser.send(SplitCommand::With {
        target,
        tab: third,
        side,
    });
    browser.send(SwitcherCommand::Next);
    let tabs = &browser.window().switcher().unwrap().tabs;
    assert_eq!(*tabs, [third, first]);
}

#[test]
fn favourites_take_part_but_not_the_tabs_of_other_spaces() {
    let mut browser = Browser::new();
    let [first, second, third] = open_three(&mut browser);
    browser.send(TabCommand::ToggleFavorite(first));
    browser.arrange(|state| {
        let mut ids = solstice_domain::ids::IdSequence::default();
        ids.skip_past(900);
        let all = &mut *state.workspace;
        let new = solstice_domain::workspace::NewSpace {
            name: "Work".into(),
            icon: String::new(),
            theme: solstice_domain::theme::SpaceTheme::default(),
            profile: all.profiles()[0].id,
        };
        let space = all.create_space(&mut ids, new).unwrap();
        let to = solstice_domain::workspace::Destination::Today { space, index: 0 };
        all.move_item(second, to).unwrap();
    });
    browser.send(SwitcherCommand::Next);
    let tabs = &browser.window().switcher().unwrap().tabs;
    assert_eq!(*tabs, [third, first]);
}

#[test]
fn after_a_launch_the_tabs_of_the_day_are_offered() {
    let mut browser = Browser::new();
    let [first, second, third] = open_three(&mut browser);
    let mut browser = browser.relaunch();
    browser.send(SwitcherCommand::Next);
    let mut tabs = browser.window().switcher().unwrap().tabs.clone();
    assert_eq!(tabs.remove(0), third);
    tabs.sort();
    assert_eq!(tabs, [first, second]);
}

/// A window that shows nothing yet, in a space with tabs.
fn new_window(browser: &mut Browser) {
    browser.send(WindowCommand::New);
    assert_eq!(browser.active_tab(), None);
}

#[test]
fn with_nothing_on_screen_the_switcher_opens_on_the_most_recent_tab() {
    let mut browser = Browser::new();
    let [_, second, third] = open_three(&mut browser);
    new_window(&mut browser);
    browser.send(SwitcherCommand::Next);
    assert_eq!(selected(&browser), Some(third));
    browser.send(SwitcherCommand::Next);
    assert_eq!(selected(&browser), Some(second));
}

#[test]
fn with_nothing_on_screen_going_backwards_starts_with_the_oldest() {
    let mut browser = Browser::new();
    open_three(&mut browser);
    new_window(&mut browser);
    browser.send(SwitcherCommand::Previous);
    let tabs = &browser.window().switcher().unwrap().tabs;
    assert_eq!(selected(&browser), tabs.last().copied());
}

#[test]
fn the_only_tab_can_be_reached_when_it_is_not_on_screen() {
    let mut browser = Browser::new();
    let tab = browser.open("https://example.com/");
    new_window(&mut browser);
    let can_switch = is_available(browser.state(), browser.window(), ids::SWITCH_TAB);
    assert!(can_switch);
    browser.send(SwitcherCommand::Next);
    browser.send(SwitcherCommand::Commit);
    assert_eq!(browser.active_tab(), Some(tab));
}

#[test]
fn there_is_nowhere_to_go_from_the_only_tab_once_the_switcher_shows_it() {
    let mut browser = Browser::new();
    browser.open("https://example.com/");
    new_window(&mut browser);
    browser.send(SwitcherCommand::Next);
    for action in [ids::SWITCH_TAB, ids::SWITCH_TAB_BACK] {
        let can_switch = is_available(browser.state(), browser.window(), action);
        assert!(!can_switch, "{action}");
    }
}
