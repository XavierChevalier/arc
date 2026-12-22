//! Tabs side by side.

#![expect(
    clippy::expect_used,
    reason = "a test that goes wrong should stop at once"
)]

use proptest::prelude::*;
use solstice_application::Event;
use solstice_application::event::WindowEvent;
use solstice_application::features::splits::SplitCommand;
use solstice_application::features::tabs::TabCommand;
use solstice_application::features::toasts::{Message, Problem};
use solstice_domain::ids::{ItemId, SplitId, TabId};
use solstice_domain::page::Disposition;
use solstice_domain::workspace::{MAX_PANES, Split, SplitAxis, SplitSide};
use solstice_testkit::browser::Browser;

fn join(browser: &mut Browser, target: impl Into<ItemId>, tab: TabId, side: SplitSide) {
    let target = target.into();
    browser.send(SplitCommand::With { target, tab, side });
}

fn split_of(browser: &Browser, tab: TabId) -> Split {
    let workspace = &browser.state().workspace;
    workspace.split_of(tab).expect("a split").clone()
}

fn pair(browser: &mut Browser) -> (TabId, TabId, SplitId) {
    let left = browser.open("https://left.example/");
    let right = browser.open("https://right.example/");
    join(browser, left, right, SplitSide::Right);
    let split = split_of(browser, left).id;
    (left, right, split)
}

fn today(browser: &Browser) -> Vec<ItemId> {
    browser.state().workspace.spaces()[0].today.clone()
}

#[test]
fn two_tabs_share_the_window() {
    let mut browser = Browser::new();
    let (left, right, split) = pair(&mut browser);
    assert_eq!(split_of(&browser, left).panes, [left, right]);
    assert_eq!(browser.engine().visible_pages(), [left, right]);
    assert_eq!(browser.active_tab(), Some(right));
    assert_eq!(today(&browser), [ItemId::from(split)]);
}

#[test]
fn a_tab_brought_on_top_makes_a_column() {
    let mut browser = Browser::new();
    let below = browser.open("https://below.example/");
    let above = browser.open("https://above.example/");
    join(&mut browser, below, above, SplitSide::Top);
    let split = split_of(&browser, below);
    assert_eq!(
        (split.axis, split.panes),
        (SplitAxis::Column, vec![above, below])
    );
}

#[test]
fn a_favourite_is_copied_before_it_joins_a_split() {
    let mut browser = Browser::new();
    let favourite = browser.open("https://mail.example/");
    browser.send(TabCommand::ToggleFavorite(favourite));
    let tab = browser.open("https://right.example/");
    join(&mut browser, favourite, tab, SplitSide::Right);
    let split = split_of(&browser, tab);
    let copy = split.panes[0];
    assert_ne!(copy, favourite);
    assert_eq!(
        browser.engine().page(copy).unwrap().url,
        "https://mail.example/"
    );
    let favourites = &browser.state().workspace.profiles()[0].favorites;
    assert_eq!(*favourites, [favourite]);
}

#[test]
fn a_full_split_refuses_one_more_tab_and_says_so() {
    let mut browser = Browser::new();
    let (left, _, _) = pair(&mut browser);
    for _ in 2..=MAX_PANES {
        let tab = browser.open("https://more.example/");
        join(&mut browser, left, tab, SplitSide::Right);
    }
    assert_eq!(split_of(&browser, left).panes.len(), MAX_PANES);
    let full = Message::Problem(Problem::SplitFull);
    assert_eq!(browser.window().toasts[0].message, full);
    assert_eq!(today(&browser).len(), 2);
}

#[test]
fn an_address_opens_in_a_pane_beside_the_active_tab() {
    let mut browser = Browser::new();
    let tab = browser.open("https://left.example/");
    let (url, disposition) = ("https://right.example/".into(), Disposition::Split);
    browser.send(TabCommand::Open { url, disposition });
    let split = split_of(&browser, tab);
    assert_eq!(split.panes[0], tab);
    let page = browser.engine().page(split.panes[1]).unwrap();
    assert_eq!(
        (page.url.as_str(), page.visible),
        ("https://right.example/", true)
    );
}

#[test]
fn the_pane_with_the_keyboard_is_the_active_tab() {
    let mut browser = Browser::new();
    let (left, right, _) = pair(&mut browser);
    let window = browser.window_id();
    let focused = |tab| Event::Window(window, WindowEvent::PageFocused(tab));
    browser.handle(focused(Some(left)));
    assert_eq!(browser.active_tab(), Some(left));
    // The keyboard goes to the interface: the user still works with the same pane.
    browser.handle(focused(None));
    assert_eq!(browser.active_tab(), Some(left));
    browser.send(SplitCommand::FocusPane(right));
    assert_eq!(browser.active_tab(), Some(right));
}

#[test]
fn a_page_that_is_not_on_screen_cannot_take_the_keyboard() {
    let mut browser = Browser::new();
    let hidden = browser.open("https://hidden.example/");
    let shown = browser.open("https://shown.example/");
    let window = browser.window_id();
    browser.handle(Event::Window(
        window,
        WindowEvent::PageFocused(Some(hidden)),
    ));
    assert_eq!(browser.active_tab(), Some(shown));
}

#[test]
fn a_detached_pane_becomes_a_tab_just_after_the_split() {
    let mut browser = Browser::new();
    let (left, right, _) = pair(&mut browser);
    browser.send(SplitCommand::Detach(left));
    assert_eq!(today(&browser), [ItemId::from(right), left.into()]);
    assert_eq!(browser.active_tab(), Some(right));
    assert_eq!(browser.engine().visible_pages(), [right]);
    assert_eq!(browser.engine().open_pages(), [left, right]);
}

#[test]
fn a_separated_split_gives_its_tabs_back() {
    let mut browser = Browser::new();
    let (left, right, split) = pair(&mut browser);
    browser.send(SplitCommand::Separate(split));
    assert_eq!(today(&browser), [ItemId::from(left), right.into()]);
    assert_eq!(browser.engine().visible_pages(), [right]);
}

#[test]
fn panes_change_size_direction_and_order() {
    let mut browser = Browser::new();
    let (left, right, split) = pair(&mut browser);
    let width = |browser: &Browser, tab| browser.engine().page(tab).unwrap().size.width;
    let before = width(&browser, left);
    let (divider, position) = (0, 0.7);
    browser.send(SplitCommand::ResizeDivider {
        split,
        divider,
        position,
    });
    assert!(width(&browser, left) > before && width(&browser, right) < before);
    browser.send(SplitCommand::ToggleAxis(split));
    assert_eq!(split_of(&browser, left).axis, SplitAxis::Column);
    let (tab, index) = (right, 0);
    browser.send(SplitCommand::MovePane { tab, index });
    assert_eq!(split_of(&browser, left).panes, [right, left]);
}

#[test]
fn orders_about_a_split_that_left_are_ignored() {
    let mut browser = Browser::new();
    let (left, right, split) = pair(&mut browser);
    browser.send(SplitCommand::Separate(split));
    browser.take_effects();
    let (divider, position) = (0, 0.7);
    browser.send(SplitCommand::ResizeDivider {
        split,
        divider,
        position,
    });
    browser.send(SplitCommand::ToggleAxis(split));
    browser.send(SplitCommand::Separate(split));
    browser.send(SplitCommand::Detach(left));
    join(&mut browser, TabId(9_999), right, SplitSide::Left);
    join(&mut browser, right, right, SplitSide::Left);
    assert_eq!(browser.take_effects(), []);
    assert_eq!(browser.window().toasts, []);
}

#[derive(Clone, Debug)]
enum Step {
    Open,
    Join(usize, usize, bool),
    Detach(usize),
    Close(usize),
    Activate(usize),
    Pin(usize),
    Favorite(usize),
    Reopen,
}

fn steps() -> impl Strategy<Value = Vec<Step>> {
    let step = prop_oneof![
        3 => Just(Step::Open),
        3 => (0..9_usize, 0..9_usize, any::<bool>()).prop_map(|(a, b, side)| Step::Join(a, b, side)),
        1 => (0..9_usize).prop_map(Step::Detach),
        2 => (0..9_usize).prop_map(Step::Close),
        2 => (0..9_usize).prop_map(Step::Activate),
        1 => (0..9_usize).prop_map(Step::Pin),
        1 => (0..9_usize).prop_map(Step::Favorite),
        1 => Just(Step::Reopen),
    ];
    prop::collection::vec(step, 1..25)
}

fn take(browser: &mut Browser, step: &Step) {
    let tabs: Vec<_> = browser.state().workspace.tabs().map(|tab| tab.id).collect();
    let nth = |index: usize| {
        tabs.get(index % tabs.len().max(1))
            .copied()
            .unwrap_or(TabId(0))
    };
    match *step {
        Step::Open => {
            browser.open("https://example.com/");
        }
        Step::Join(target, tab, leading) => {
            let side = if leading {
                SplitSide::Left
            } else {
                SplitSide::Bottom
            };
            join(browser, nth(target), nth(tab), side);
        }
        Step::Detach(tab) => browser.send(SplitCommand::Detach(nth(tab))),
        Step::Close(tab) => browser.send(TabCommand::Close(nth(tab).into())),
        Step::Activate(tab) => browser.activate(nth(tab)),
        Step::Pin(tab) => browser.send(TabCommand::TogglePin(nth(tab).into())),
        Step::Favorite(tab) => browser.send(TabCommand::ToggleFavorite(nth(tab))),
        Step::Reopen => browser.send(TabCommand::ReopenClosed),
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(96))]

    /// Whatever the user does, what is on screen is what the engine shows, and no page is left
    /// without a tab.
    #[test]
    fn the_engine_shows_exactly_the_panes_on_screen(steps in steps()) {
        let mut browser = Browser::new();
        for step in &steps {
            take(&mut browser, step);
            let mut panes = browser.state().active_panes(browser.window());
            panes.sort();
            prop_assert_eq!(browser.engine().visible_pages(), panes, "after {:?}", step);
            for page in browser.engine().open_pages() {
                prop_assert!(browser.state().workspace.tab(page).is_some(), "after {:?}", step);
            }
        }
    }
}

#[test]
fn an_address_has_no_pane_beside_a_full_split_and_the_user_is_told_why() {
    let mut browser = Browser::new();
    let first = browser.open("https://pane0.example/");
    for index in 1..MAX_PANES {
        let tab = browser.open(&format!("https://pane{index}.example/"));
        join(&mut browser, first, tab, SplitSide::Right);
    }
    let before = browser.state().workspace.tabs().count();
    let (url, disposition) = ("https://more.example/".into(), Disposition::Split);
    browser.send(TabCommand::Open { url, disposition });
    assert_eq!(browser.state().workspace.tabs().count(), before);
    let said = &browser.window().toasts[0].message;
    assert_eq!(*said, Message::Problem(Problem::SplitFull));
}
