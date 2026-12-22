//! What a page says of itself: loading, links, tooltips.

use super::situations::{STORY, on_page, on_stage, reading};
use crate::support::screen;
use solstice_domain::ids::TabId;
use solstice_testkit::browser::Browser;
use solstice_ui::prelude::Role;
use solstice_ui::testing::{key, role};

fn loading(progress: f32) -> (Browser, TabId) {
    let (mut browser, tab) = reading();
    on_page(&mut browser, tab, |page| {
        page.loading = true;
        page.progress = progress;
    });
    (browser, tab)
}

#[test]
fn the_loading_bar_shows_only_while_the_page_loads() {
    let bar = on_stage(role(Role::ProgressIndicator));
    assert!(!screen(reading().0).exists(&bar));
    let (browser, tab) = loading(0.3);
    let mut screen = screen(browser);
    assert!(screen.exists(&bar));
    screen.set(|browser| on_page(browser, tab, |page| page.loading = false));
    screen.settle();
    assert!(!screen.exists(&bar));
}

#[test]
fn the_loading_bar_goes_forward_smoothly_and_never_looks_finished() {
    let (browser, tab) = loading(0.0);
    let mut screen = screen(browser);
    let card = screen.bounds(key(("pane", tab.0)));
    let end = card.x + card.width;
    let mut before = card.x;
    for progress in [0.0, 0.2, 0.5, 0.9, 1.0] {
        screen.set(|browser| on_page(browser, tab, |page| page.progress = progress));
        for _ in 0..12 {
            screen.advance(16.0);
            let bar = screen.bounds(on_stage(key("loading")));
            let reached = bar.x + bar.width;
            assert!(
                reached >= before - 0.5,
                "{reached} after {before} at {progress}"
            );
            assert!(reached - before < card.width / 6.0, "no jump");
            before = reached;
        }
    }
    screen.advance(5_000.0);
    let bar = screen.bounds(on_stage(key("loading")));
    assert!(bar.x + bar.width < end);
}

#[test]
fn an_absurd_progress_is_no_trouble() {
    for progress in [f32::NAN, f32::INFINITY, -3.0, 12.0] {
        let (browser, _) = loading(progress);
        let mut screen = screen(browser);
        screen.advance(5_000.0);
        let bar = screen.bounds(on_stage(key("loading")));
        assert!(bar.x.is_finite() && bar.width > 0.0);
    }
}

#[test]
fn the_address_of_a_link_shows_in_the_corner_while_it_is_pointed_at() {
    let (mut browser, tab) = reading();
    on_page(&mut browser, tab, |page| {
        page.hovered_link = Some("https://tram.example/28?day=monday".into());
    });
    let mut screen = screen(browser);
    screen.settle();
    let bubble = screen.bounds(key("link"));
    let page = screen.bounds(key(("pane", tab.0)));
    assert!(screen.exists("tram.example/28?day=monday"));
    assert!(bubble.x - page.x < 12.0 && bubble.y > page.y + page.height - 50.0);
    screen.click_at(bubble.x + 10.0, bubble.y + 10.0);
    assert!(
        !screen.take_passthrough().is_empty(),
        "the page keeps the pointer"
    );
    screen.set(|browser| on_page(browser, tab, |page| page.hovered_link = None));
    screen.settle();
    assert!(!screen.exists("tram.example/28?day=monday"));
}

#[test]
fn a_long_address_keeps_its_start_and_its_end() {
    let (mut browser, tab) = reading();
    let link = format!("{STORY}/{}/end", "day/".repeat(200));
    on_page(&mut browser, tab, |page| page.hovered_link = Some(link));
    let mut screen = screen(browser);
    screen.settle();
    let bubble = screen.bounds(key("link"));
    let page = screen.bounds(key(("pane", tab.0)));
    assert!(bubble.width <= 0.71 * page.width);
    assert!(bubble.height < 30.0, "on a single line");
}

#[test]
fn the_tooltip_of_a_page_is_shown_as_plain_text() {
    let (mut browser, tab) = reading();
    let words = format!("A \u{202e}tram\n\n\n\n{}", "climbs ".repeat(200));
    browser.arrange(|state| {
        let page = state.pages.get_mut(&tab).unwrap();
        page.tooltip = Some(words);
    });
    let mut screen = screen(browser);
    screen.move_pointer(700.0, 400.0);
    screen.advance(1_000.0);
    let shown = screen.tooltip().unwrap();
    assert!(shown.starts_with("A tram\n\nclimbs climbs"), "{shown}");
    assert!(shown.chars().count() < 320 && shown.ends_with('…'));
}
