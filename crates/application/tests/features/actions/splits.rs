//! Tabs side by side.

use super::*;

#[test]
fn a_split_on_the_right_asks_which_tab() {
    let mut browser = Browser::new();
    browser.open("https://example.com/");
    let expected = CommandBarCommand::Open(CommandBarMode::AddSplit).into();
    assert_eq!(command(&browser, ids::SPLIT_RIGHT), Some(expected));
}

#[test]
fn a_split_below_takes_the_tab_used_before() {
    let mut browser = Browser::new();
    let first = browser.open("https://one.example/");
    assert_eq!(command(&browser, ids::SPLIT_BELOW), None);
    browser.open("https://two.example/");
    browser.activate(first);
    let last = browser.open("https://three.example/");
    let expected = SplitCommand::With {
        target: last.into(),
        tab: first,
        side: SplitSide::Bottom,
    };
    assert_eq!(command(&browser, ids::SPLIT_BELOW), Some(expected.into()));
}

#[test]
fn a_full_split_takes_no_more() {
    let mut browser = Browser::new();
    let tabs: Vec<TabId> = (0..5)
        .map(|index| browser.open(&format!("https://site{index}.example/")))
        .collect();
    let id = split(&mut browser, tabs[0], tabs[1]);
    browser.arrange(|state| {
        for tab in &tabs[2..4] {
            state.workspace.add_pane(id, *tab, 0).unwrap();
        }
    });
    assert_eq!(command(&browser, ids::SPLIT_RIGHT), None);
    assert_eq!(command(&browser, ids::SPLIT_BELOW), None);
}

#[test]
fn the_keyboard_can_always_leave_a_page_for_another_part_of_the_window() {
    let mut browser = Browser::new();
    browser.open("https://one.example/");
    for (action, way) in [
        (ids::FOCUS_NEXT_PANE, KeyboardMove::Next),
        (ids::FOCUS_PREVIOUS_PANE, KeyboardMove::Previous),
    ] {
        browser.take_effects();
        browser.send(Command::Action(action));
        let window = browser.window_id();
        let expected = Effect::Window(window, WindowRequest::MoveKeyboard(way));
        assert_eq!(browser.take_effects(), [expected]);
    }
}

#[test]
fn closing_a_pane_leaves_the_others_on_screen_even_in_a_kept_split() {
    let mut browser = Browser::new();
    let right = browser.open("https://right.example/");
    let left = browser.open("https://left.example/");
    let id = split(&mut browser, left, right);
    let space = browser.window().space;
    browser.arrange(|state| {
        let destination = Destination::Pinned { space, index: 0 };
        state.workspace.move_item(id, destination).unwrap();
    });
    let separate = SplitCommand::Separate(id);
    let separated = command(&browser, ids::SEPARATE_SPLIT);
    assert_eq!(separated, Some(separate.into()));
    let close = command(&browser, ids::CLOSE_PANE).unwrap();
    browser.send(close);
    assert_eq!(browser.active_tab(), Some(right));
    assert_eq!(browser.engine().visible_pages(), [right]);
    let pinned = &browser.state().workspace.spaces()[0].pinned;
    assert_eq!(*pinned, [right.into(), left.into()]);
}
