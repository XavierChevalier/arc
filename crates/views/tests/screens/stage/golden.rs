//! Reference pictures of the card.

use super::situations::{
    around, in_french, in_the_dark, on_page, on_stage, on_window, open, pictured, preview, reading,
    two_panes, whole_card,
};
use crate::support::Screen;
use solstice_application::features::browsing::PageMenu;
use solstice_application::ports::engine::{ContextTarget, EngineEvent};
use solstice_application::state::WindowKind;
use solstice_domain::geometry::{Point, Rect};
use solstice_domain::page::{FindState, PageError};
use solstice_testkit::browser::{Browser, WINDOW};
use solstice_testkit::golden::assert_golden;
use solstice_ui::PointerButton;
use solstice_ui::prelude::Role;
use solstice_ui::testing::{button, key, role};

fn nothing(_: &mut Screen) {}

/// The top of the card, as high as asked, from one side to the other.
fn top(height: f32) -> impl FnOnce(&Screen) -> Rect {
    move |screen| Rect {
        height,
        ..whole_card(screen)
    }
}

#[test]
fn a_clear_sky() {
    let middle = |screen: &Screen| {
        let middle = whole_card(screen).center();
        Rect::new((middle.x - 260.0).round(), middle.y - 180.0, 520.0, 360.0)
    };
    let sky = pictured(Browser::new(), middle, nothing);
    assert_golden("screens/stage-clear-sky", &sky);
}

#[test]
fn the_controls_of_a_pane_at_night() {
    let (mut browser, _) = two_panes();
    browser.arrange(in_the_dark);
    browser.arrange(in_french);
    let panes = pictured(browser, top(160.0), |screen| {
        let pane = role(Role::Group).containing("Three days");
        screen.hover(key("notch").within(pane));
    });
    assert_golden("screens/stage-panes-night", &panes);
}

#[test]
fn the_toolbar_of_a_mini_window() {
    let (mut browser, tab) = reading();
    on_window(&mut browser, |window| {
        window.kind = WindowKind::Mini;
        window.mini_tab = Some(tab);
    });
    on_page(&mut browser, tab, |page| page.can_go_back = true);
    let bar = |_: &Screen| Rect::new(0.0, 0.0, WINDOW.width, 64.0);
    assert_golden(
        "screens/stage-mini-toolbar",
        &pictured(browser, bar, nothing),
    );
}

#[test]
fn a_toolbar_that_tells_the_zoom() {
    let (mut browser, tab) = reading();
    browser.arrange(|state| state.settings.show_toolbar = true);
    browser.report(EngineEvent::ZoomChanged { tab, factor: 1.5 });
    let bar = |screen: &Screen| {
        let bar = screen.bounds(on_stage(role(Role::Toolbar)));
        Rect::new(
            bar.x.round(),
            bar.y.round(),
            bar.width.round(),
            bar.height.round(),
        )
    };
    assert_golden(
        "screens/stage-zoomed-toolbar",
        &pictured(browser, bar, nothing),
    );
}

#[test]
fn a_search_in_the_page() {
    let (mut browser, tab) = reading();
    on_page(&mut browser, tab, |page| {
        page.find = Some(FindState {
            query: "tram".into(),
            current: 3,
            total: 12,
        });
    });
    let bar = pictured(browser, around(role(Role::Search)), nothing);
    assert_golden("screens/stage-find", &bar);
}

#[test]
fn a_page_that_loads_with_the_pointer_on_a_link() {
    let (mut browser, tab) = reading();
    browser.arrange(|state| state.settings.reduce_motion = true);
    on_page(&mut browser, tab, |page| {
        page.loading = true;
        page.progress = 0.6;
        page.hovered_link = Some("https://example.com/stories/lisbon/the-tram-that-climbs".into());
    });
    assert_golden(
        "screens/stage-loading",
        &pictured(browser, whole_card, nothing),
    );
}

#[test]
fn the_menu_of_a_link_at_night() {
    let (mut browser, tab) = reading();
    browser.arrange(in_the_dark);
    let target = ContextTarget {
        position: Point::new(200.0, 100.0),
        link: Some("https://tram.example/".into()),
        selection: Some("the yellow tram number twenty eight climbs the hill".into()),
        ..ContextTarget::default()
    };
    on_window(&mut browser, |window| {
        window.page_menu = Some(PageMenu { tab, target });
    });
    let menu = pictured(browser, around(role(Role::Menu)), nothing);
    assert_golden("screens/stage-page-menu-night", &menu);
}

#[test]
fn a_page_that_floats_over_the_card() {
    let (mut browser, _) = reading();
    preview(
        &mut browser,
        "https://recipes.example/",
        "Pastéis de nata, the slow way",
    );
    let floating = pictured(browser, whole_card, nothing);
    assert_golden("screens/stage-preview", &floating);
}

#[test]
fn a_site_that_cannot_be_found_at_night() {
    let (mut browser, tab) = reading();
    browser.arrange(in_the_dark);
    browser.arrange(in_french);
    on_page(&mut browser, tab, |page| {
        page.error = Some(PageError {
            code: -105,
            name: "ERR_NAME_NOT_RESOLVED".into(),
            url: "https://a-rather-long-name-for-a-site.example.com/".into(),
        });
    });
    let retry = on_stage(button("Réessayer"));
    let told = pictured(browser, whole_card, move |screen| screen.hover(retry));
    assert_golden("screens/stage-not-found-night", &told);
}

#[test]
fn a_tab_carried_over_the_card() {
    let (mut browser, tab) = reading();
    open(&mut browser, "https://tram.example/", "Tram 28");
    browser.activate(tab);
    let carried = pictured(browser, top(500.0), |screen| {
        let row = role(Role::TreeItem).named("Tram 28");
        let [row, card] = [screen.bounds(row), screen.bounds(key("card"))];
        screen.move_pointer(row.x + 40.0, row.y + row.height / 2.0);
        screen.press_button(PointerButton::Primary);
        screen.move_pointer(row.x + 60.0, row.y + row.height / 2.0);
        // Low enough for the row that follows the pointer to be out of the picture.
        screen.move_pointer(card.x + card.width - 40.0, card.y + card.height - 120.0);
    });
    assert_golden("screens/stage-drop", &carried);
}
