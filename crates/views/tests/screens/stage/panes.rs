//! Pages side by side.

#![expect(
    clippy::expect_used,
    clippy::panic,
    reason = "a test that goes wrong should stop at once"
)]

use super::situations::{STORY, on_page, on_stage, on_window, reading, split, two_panes};
use crate::support::{Screen, screen};
use proptest::prelude::*;
use solstice_application::Command;
use solstice_application::features::sidebar::SidebarCommand;
use solstice_application::features::splits::SplitCommand;
use solstice_application::features::tabs::TabCommand;
use solstice_domain::geometry::Rect;
use solstice_domain::ids::TabId;
use solstice_domain::layout::GAP;
use solstice_domain::workspace::SplitSide;
use solstice_testkit::browser::{Browser, WINDOW};
use solstice_ui::prelude::{Key, Role};
use solstice_ui::scene::{Color, Command as Paint, Fill};
use solstice_ui::testing::{Query, button, key, role};

const DIVIDER: &str = "Width of the panes";

fn controls_of(title: &str) -> Query {
    let pane = role(Role::Group).named(format!("Pane: {title}"));
    role(Role::Toolbar).named("Pane controls").within(pane)
}

/// Uses a button of the bar at the top of a pane, which unfolds under the pointer.
fn press(screen: &mut Screen, pane: &str, action: &str) {
    screen.hover(controls_of(pane));
    screen.settle();
    screen.click(button(action).within(controls_of(pane)));
}

fn position_asked(screen: &Screen) -> f32 {
    match screen.messages().last() {
        Some(Command::Split(SplitCommand::ResizeDivider { position, .. })) => *position,
        other => panic!("not a divider: {other:?}"),
    }
}

fn with_ratios(ratios: &[f32]) -> Browser {
    let pages = [
        (STORY, "One"),
        ("https://b.example/", "Two"),
        ("https://c.example/", "Three"),
    ];
    let (mut browser, tabs) = split(SplitSide::Right, &pages[..ratios.len()]);
    browser.arrange(|state| {
        let split = state.workspace.split_of(tabs[0]).expect("a split").id;
        let sized = state.workspace.set_ratios(split, ratios);
        sized.expect("as many ratios as panes");
    });
    browser
}

#[test]
fn pages_of_a_split_share_the_card() {
    let (browser, tabs) = two_panes();
    let layout = browser.state().layout(browser.window());
    let screen = screen(browser);
    let shown = screen.frame().surfaces.iter().map(|page| {
        let rect = page.rect;
        (
            TabId(page.surface),
            Rect::new(rect.x, rect.y, rect.width, rect.height),
        )
    });
    let shown: Vec<_> = shown.collect();
    assert_eq!(
        shown,
        [
            (tabs[0], layout.panes[0].rect),
            (tabs[1], layout.panes[1].rect)
        ]
    );
}

#[test]
fn dragging_a_divider_gives_room_to_a_pane() {
    let (browser, _) = two_panes();
    let card = browser.state().layout(browser.window()).card;
    let mut screen = screen(browser);
    screen.drag_by(DIVIDER, 100.0, 40.0);
    let asked = position_asked(&screen);
    let expected = 0.5 + 100.0 / (card.width - GAP);
    assert!(
        (asked - expected).abs() < 0.01,
        "{asked} instead of {expected}"
    );
}

#[test]
fn a_double_click_on_a_divider_evens_its_two_panes_only() {
    let mut screen = screen(with_ratios(&[0.2, 0.4, 0.4]));
    let divider = screen.find_all(on_stage(role(Role::Splitter)))[0].bounds;
    screen.click_at(divider.x + 4.0, divider.y + 100.0);
    screen.click_at(divider.x + 4.0, divider.y + 100.0);
    let asked = position_asked(&screen);
    assert!((asked - 0.3).abs() < 0.01, "{asked}");
}

#[test]
fn the_keyboard_moves_a_divider_too() {
    let mut screen = screen(two_panes().0);
    screen.request_focus(("divider", 0));
    screen.press_key(Key::ArrowRight);
    let wider = position_asked(&screen);
    screen.press_key(Key::ArrowLeft);
    let back = position_asked(&screen);
    assert!(wider > 0.5 && (back - 0.5).abs() < 0.01, "{wider}, {back}");
}

#[test]
fn the_bar_of_a_pane_moves_turns_detaches_and_closes_it() {
    let (browser, tabs) = two_panes();
    let split = browser.state().workspace.split_of(tabs[0]).unwrap().id;
    let title = "Three days in Lisbon";
    let expected: [(&str, Command); 4] = [
        (
            "Move right",
            SplitCommand::MovePane {
                tab: tabs[0],
                index: 2,
            }
            .into(),
        ),
        (
            "One above the other",
            SplitCommand::ToggleAxis(split).into(),
        ),
        (
            "Take out of the split",
            SplitCommand::Detach(tabs[0]).into(),
        ),
        ("Close", TabCommand::Close(tabs[0].into()).into()),
    ];
    for (action, command) in expected {
        let mut screen = screen(two_panes().0);
        press(&mut screen, title, action);
        assert_eq!(screen.messages().last(), Some(&command), "{action}");
    }
}

#[test]
fn the_bar_of_a_pane_moves_it_past_its_neighbour() {
    let pages = [(STORY, "One"), ("https://b.example/", "Two")];
    for (side, onward) in [(SplitSide::Right, "right"), (SplitSide::Bottom, "down")] {
        let mut screen = screen(split(side, &pages).0);
        press(&mut screen, "One", &format!("Move {onward}"));
        let (mut browser, tabs) = split(side, &pages);
        browser.send(screen.messages().last().expect("a command").clone());
        let moved = browser.state().workspace.split_of(tabs[0]);
        assert_eq!(moved.expect("a split").panes, [tabs[1], tabs[0]]);
    }
}

#[test]
fn a_pane_at_the_edge_moves_one_way_only() {
    let mut screen = screen(two_panes().0);
    screen.hover(controls_of("Map of the old town"));
    screen.settle();
    let bar = controls_of("Map of the old town");
    assert!(screen.find(button("Move right").within(&bar)).disabled);
    assert!(!screen.find(button("Move left").within(&bar)).disabled);
}

#[test]
fn the_bar_stays_folded_until_the_pointer_comes() {
    let mut screen = screen(two_panes().0);
    let bar = controls_of("Three days in Lisbon");
    let folded = screen.bounds(&bar);
    screen.hover(&bar);
    screen.settle();
    let unfolded = screen.bounds(&bar);
    assert!(folded.height < 14.0 && unfolded.height > 30.0);
    screen.leave();
    screen.settle();
    assert_eq!(screen.bounds(&bar), folded);
}

#[test]
fn a_page_alone_has_no_bar() {
    let screen = screen(reading().0);
    assert!(!screen.exists(on_stage(role(Role::Toolbar))));
    assert!(!screen.exists(on_stage(role(Role::Splitter))));
}

#[test]
fn a_mark_goes_with_the_pane_that_has_the_attention() {
    let (browser, tabs) = two_panes();
    let panes = browser.state().layout(browser.window()).panes;
    let mut screen = screen(browser);
    for (tab, pane) in tabs.iter().zip(&panes) {
        screen.set(|browser| browser.activate(*tab));
        screen.settle();
        let mark = screen.bounds(key("mark"));
        let middle = mark.x + mark.width / 2.0;
        assert!((middle - pane.rect.center().x).abs() < 1.0);
        assert!(mark.y + mark.height <= pane.rect.y, "outside of the page");
    }
}

#[test]
fn a_press_on_a_pane_without_a_page_gives_it_the_attention() {
    let (mut browser, tabs) = two_panes();
    on_page(&mut browser, tabs[1], |page| page.crashed = true);
    let mut screen = screen(browser);
    screen.click("This page stopped working");
    let asked = [Command::from(SplitCommand::FocusPane(tabs[1]))];
    assert_eq!(screen.messages(), asked);
}

#[test]
fn a_page_that_covers_the_window_is_alone_in_it() {
    let (mut browser, tabs) = two_panes();
    on_window(&mut browser, |window| window.covering_tab = Some(tabs[1]));
    let screen = screen(browser);
    let surfaces = &screen.frame().surfaces;
    let page = surfaces
        .iter()
        .find(|page| page.surface == tabs[1].0)
        .unwrap();
    let [wide, high] = [
        page.rect.width - WINDOW.width,
        page.rect.height - WINDOW.height,
    ];
    assert!(wide.abs() < 0.5 && high.abs() < 0.5, "{:?}", page.rect);
    assert!(!screen.exists(on_stage(role(Role::Toolbar))));
    assert!(!screen.exists(on_stage(role(Role::Splitter))));
}

/// Where the pages are, one frame after the other, until they rest.
fn frames(screen: &mut Screen, tabs: &[TabId]) -> Vec<Vec<Rect>> {
    let mut frames = Vec::new();
    while frames.len() < 60 {
        frames.push(tabs.iter().map(|tab| sheet(screen, *tab)).collect());
        screen.advance(16.0);
    }
    frames
}

/// The sheet of a pane, which cuts its page.
fn sheet(screen: &Screen, tab: TabId) -> Rect {
    let bounds = screen.bounds(on_stage(key(("pane", tab.0))));
    Rect::new(bounds.x, bounds.y, bounds.width, bounds.height)
}

#[test]
fn the_card_follows_the_sidebar_that_goes_away() {
    let (browser, tab) = reading();
    let mut screen = screen(browser);
    screen.settle();
    let before = sheet(&screen, tab);
    screen.click(button("Hide the sidebar"));
    let frames = frames(&mut screen, &[tab]);
    assert!((frames[0][0].x - before.x).abs() < 20.0, "{:?}", frames[0]);
    for pair in frames.windows(2) {
        let (now, next) = (pair[0][0], pair[1][0]);
        assert!(
            next.x <= now.x + 0.6 && now.x - next.x < 40.0,
            "{now:?} then {next:?}"
        );
        assert!(
            (next.right() - before.right()).abs() < 1.6,
            "the right side moves: {next:?}"
        );
    }
    let end = frames.last().unwrap()[0];
    assert!(end.x < 20.0 && end.width > before.width + 200.0, "{end:?}");
}

#[test]
fn a_sidebar_called_back_on_the_way_out_turns_from_where_it_is() {
    let (browser, tab) = reading();
    let mut screen = screen(browser);
    screen.settle();
    let whole = sheet(&screen, tab);
    let toggle = |screen: &mut Screen| screen.set(|b| b.send(SidebarCommand::Toggle));
    toggle(&mut screen);
    screen.advance(80.0);
    let turning = sheet(&screen, tab);
    assert!(
        turning.x < whole.x - 30.0 && turning.x > 30.0,
        "{turning:?}"
    );
    toggle(&mut screen);
    let turned = sheet(&screen, tab);
    assert!(
        (turned.x - turning.x).abs() < 1.0,
        "{turning:?} then {turned:?}"
    );
    screen.settle();
    assert_eq!(sheet(&screen, tab), whole);
}

#[test]
fn a_page_put_beside_another_opens_as_the_first_makes_room() {
    let mut browser = Browser::new();
    let maps = super::situations::open(&mut browser, "https://maps.example/", "Map");
    let story = super::situations::open(&mut browser, STORY, "Three days in Lisbon");
    let mut screen = screen(browser);
    screen.settle();
    let whole = sheet(&screen, story);
    screen.set(|browser| {
        browser.send(SplitCommand::With {
            target: story.into(),
            tab: maps,
            side: SplitSide::Right,
        });
    });
    let frames = frames(&mut screen, &[story, maps]);
    assert!(frames[0][1].width < whole.width / 4.0, "{:?}", frames[0]);
    for panes in &frames {
        assert!(
            (panes[1].x - panes[0].right() - GAP).abs() < 12.0,
            "{panes:?}"
        );
        assert!((panes[1].right() - whole.right()).abs() < 1.6, "{panes:?}");
    }
}

#[test]
fn the_mark_of_a_pane_does_not_fly_over_the_pages() {
    let (browser, tabs) = two_panes();
    let split = browser
        .state()
        .workspace
        .split_of(tabs[0])
        .expect("a split")
        .id;
    let mut screen = screen(browser);
    screen.settle();
    screen.set(|browser| browser.send(SplitCommand::ToggleAxis(split)));
    for _ in 0..40 {
        let middle = screen.bounds(role(Role::Main)).center();
        let marks = small_and_filled(&screen, accent(&screen));
        assert!(!marks.is_empty(), "no pane has the attention");
        for mark in marks {
            let [x, y] = mark.center();
            let apart = (x - middle[0]).abs().max((y - middle[1]).abs());
            assert!(apart > 200.0, "over the pages: {mark:?}");
        }
        screen.advance(16.0);
    }
}

fn accent(screen: &Screen) -> Color {
    let browser = screen.state();
    let accent = browser.state().palette(browser.window()).accent;
    Color::from_bytes(accent.r, accent.g, accent.b)
}

fn small_and_filled(screen: &Screen, color: Color) -> Vec<solstice_ui::scene::Rect> {
    let quads = screen
        .scene()
        .commands
        .iter()
        .filter_map(|paint| match paint {
            Paint::Quad(quad) if quad.fill == Fill::Solid(color) => Some(quad.rect),
            _ => None,
        });
    quads
        .filter(|quad| quad.width.max(quad.height) < 40.0)
        .collect()
}

/// A shorter movement is a click with an unsteady hand.
fn far_enough() -> impl Strategy<Value = f32> {
    prop_oneof![-900.0_f32..-20.0, 20.0_f32..900.0]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(12))]
    #[test]
    fn a_divider_stays_between_its_neighbours(first in 0.2_f32..0.4, second in 0.2_f32..0.4, by in far_enough()) {
        let mut screen = screen(with_ratios(&[first, second, 1.0 - first - second]));
        let divider = screen.find_all(on_stage(role(Role::Splitter)))[0].bounds;
        let [x, y] = [divider.x + divider.width / 2.0, divider.y + 60.0];
        screen.move_pointer(x, y);
        screen.press_button(solstice_ui::PointerButton::Primary);
        screen.move_pointer(x + by / 2.0, y);
        screen.move_pointer(x + by, y);
        let asked = position_asked(&screen);
        prop_assert!(asked > 0.0 && asked < first + second, "{}", asked);
    }
}
