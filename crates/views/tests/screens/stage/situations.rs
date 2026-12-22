//! Situations that several tests start from.

#![expect(
    clippy::expect_used,
    reason = "a test that goes wrong should stop at once"
)]

use crate::support::{Screen, crop, draw, screen_with};
use image::RgbaImage;
use solstice_application::features::preview::Preview;
use solstice_application::features::prompts::{PageQuestion, Prompt};
use solstice_application::state::{Overlay, State, Window};
use solstice_domain::geometry::Rect;
use solstice_domain::ids::{IdSequence, PromptId, TabId, WindowId};
use solstice_domain::page::Page;
use solstice_domain::settings::LanguagePreference;
use solstice_domain::web_address::connection_security;
use solstice_domain::workspace::SplitSide;
use solstice_testkit::browser::{Browser, WINDOW};
use solstice_ui::Fonts;
use solstice_ui::prelude::Role;
use solstice_ui::testing::{Harness, Query, role};
use solstice_views::NoImages;

pub(crate) const STORY: &str = "https://example.com/stories/lisbon";

/// On the card or in the bar above it: the sidebar has buttons of the same name.
pub(crate) fn on_stage(query: impl Into<Query>) -> Query {
    query.into().within(role(Role::Main))
}

/// A browser with one page on screen.
pub(crate) fn reading() -> (Browser, TabId) {
    let mut browser = Browser::new();
    let tab = open(&mut browser, STORY, "Three days in Lisbon");
    (browser, tab)
}

/// Opens a page that says who it is.
pub(crate) fn open(browser: &mut Browser, url: &str, title: &str) -> TabId {
    let tab = browser.open_titled(url, title);
    browser.arrange(|state| {
        let page = state.pages.get_mut(&tab).expect("a live page");
        page.title = title.into();
        page.page.security = connection_security(url, false);
    });
    tab
}

/// Pages side by side, or one above the other. The last one is on screen last.
pub(crate) fn split(side: SplitSide, pages: &[(&str, &str)]) -> (Browser, Vec<TabId>) {
    let mut browser = Browser::new();
    let tabs: Vec<_> = pages
        .iter()
        .map(|(url, title)| open(&mut browser, url, title))
        .collect();
    browser.arrange(|state| {
        let mut ids = IdSequence::default();
        ids.skip_past(10_000);
        for pair in tabs.windows(2) {
            let made = state.workspace.split_with(&mut ids, pair[0], pair[1], side);
            made.expect("two tabs of the same space");
        }
    });
    browser.activate(tabs[0]);
    (browser, tabs)
}

pub(crate) fn two_panes() -> (Browser, Vec<TabId>) {
    let pages = [
        (STORY, "Three days in Lisbon"),
        ("https://maps.example.org/", "Map of the old town"),
    ];
    split(SplitSide::Right, &pages)
}

/// Changes what the engine told about a page.
pub(crate) fn on_page(browser: &mut Browser, tab: TabId, change: impl FnOnce(&mut Page)) {
    browser.arrange(|state| {
        let page = state.pages.get_mut(&tab).expect("a live page");
        change(&mut page.page);
    });
}

pub(crate) fn on_window(browser: &mut Browser, change: impl FnOnce(&mut Window)) {
    let id = browser.window_id();
    browser.arrange(|state| {
        change(state.windows.get_mut(&id).expect("the front window"));
    });
}

pub(crate) fn overlay(browser: &mut Browser, overlay: Overlay) {
    on_window(browser, |window| window.overlay = Some(overlay));
}

/// The page of a tab asks something.
pub(crate) fn ask(browser: &mut Browser, tab: TabId, question: PageQuestion) -> PromptId {
    let id = PromptId(7_000 + browser.state().prompts.len() as u64);
    browser.arrange(|state| state.prompts.push(Prompt { id, tab, question }));
    id
}

/// A page opened from a link floats over the card.
pub(crate) fn preview(browser: &mut Browser, url: &str, title: &str) -> TabId {
    let opener = browser.active_tab();
    let tab = open(browser, url, title);
    if let Some(opener) = opener {
        browser.activate(opener);
    }
    on_window(browser, |window| {
        window.preview = Some(Preview { tab, opener });
    });
    tab
}

pub(crate) fn in_french(state: &mut State) {
    state.settings.language = LanguagePreference::French;
}

pub(crate) fn in_the_dark(state: &mut State) {
    state.system.dark = true;
}

/// One window among several, which may not be the one in front.
pub(crate) fn window_of(browser: Browser, window: WindowId) -> Screen {
    Harness::new(browser, move |browser: &Browser| {
        solstice_views::window(browser.state(), window, &NoImages, browser.now(), 0)
    })
    .size(WINDOW.width, WINDOW.height)
    .on_message(move |browser, command| browser.send_from(window, command))
}

/// Room for the shadow of what a picture shows.
const HALO: f32 = 28.0;
/// Every movement is over by then, and no message has left yet.
const REST: f64 = 2_000.0;

/// The part of the card that shows an element, with some of what is around.
pub(crate) fn around(query: impl Into<Query>) -> impl FnOnce(&Screen) -> Rect {
    let query = query.into();
    move |screen| {
        let shown = screen.bounds(query);
        let card = whole_card(screen);
        let left = (shown.x - HALO).max(card.x).round();
        let top = (shown.y - HALO).max(card.y).round();
        let right = (shown.x + shown.width + HALO).min(card.right()).round();
        let bottom = (shown.y + shown.height + HALO).min(card.bottom()).round();
        Rect::new(left, top, right - left, bottom - top)
    }
}

/// The card, without the window around it, which has pictures of its own.
pub(crate) fn whole_card(screen: &Screen) -> Rect {
    let browser = screen.state();
    browser.state().layout(browser.window()).card
}

/// Draws a part of the window once nothing moves, after what the user does there.
pub(crate) fn pictured(
    browser: Browser,
    area: impl FnOnce(&Screen) -> Rect,
    gesture: impl FnOnce(&mut Screen),
) -> RgbaImage {
    let fonts = Fonts::embedded();
    let pages = browser.engine().open_pages();
    let still = browser.state().reduced_motion();
    let mut screen = screen_with(fonts.clone(), browser);
    screen.ui().set_reduced_motion(still);
    screen.advance(REST);
    gesture(&mut screen);
    screen.advance(REST);
    let picture = draw(&screen, &fonts, &pages, 1.0);
    crop(&picture, area(&screen), 1.0)
}
