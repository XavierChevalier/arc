//! Pointing at what to hide.

use super::{SITE, edited, editing, editor, engine_requests, injected_css, with_tweaks};
use solstice_application::features::tweaks::{TweakCommand, TweakPanel};
use solstice_application::ports::engine::{EngineEvent, EngineRequest};
use solstice_domain::ids::TweakId;
use solstice_domain::tweaks::Tweak;

#[test]
fn what_the_user_points_at_disappears_and_picking_goes_on() {
    let (mut browser, tab) = editing();
    browser.send(TweakCommand::ShowPanel(TweakPanel::Hidden));
    browser.take_effects();
    browser.send(TweakCommand::StartPicking);
    assert!(editor(&browser).picking);
    assert_eq!(
        engine_requests(&mut browser),
        [EngineRequest::StartPicking { tab }]
    );
    browser.report(EngineEvent::ElementPicked {
        tab,
        selector: Some("div.advert".into()),
    });
    assert_eq!(edited(&browser).hidden, ["div.advert"]);
    assert!(injected_css(&browser).contains("div.advert"));
    // The engine stops after each element.
    assert!(engine_requests(&mut browser).contains(&EngineRequest::StartPicking { tab }));
    assert!(editor(&browser).picking);
}

#[test]
fn escape_in_the_page_stops_picking() {
    let (mut browser, tab) = editing();
    browser.send(TweakCommand::StartPicking);
    browser.report(EngineEvent::ElementPicked {
        tab,
        selector: None,
    });
    assert!(!editor(&browser).picking);
    assert!(edited(&browser).hidden.is_empty());
}

#[test]
fn picking_stops_with_the_editor_or_another_panel() {
    for leaving in [
        TweakCommand::StopPicking,
        TweakCommand::ShowPanel(TweakPanel::Code),
        TweakCommand::Close,
    ] {
        let (mut browser, tab) = editing();
        browser.send(TweakCommand::StartPicking);
        browser.take_effects();
        browser.send(leaving.clone());
        assert_eq!(
            engine_requests(&mut browser)
                .iter()
                .filter(|request| **request == EngineRequest::StopPicking { tab })
                .count(),
            1,
            "{leaving:?}"
        );
        let editor = browser.window().tweak_editor.as_ref();
        assert!(editor.is_none_or(|editor| !editor.picking), "{leaving:?}");
    }
}

#[test]
fn another_page_ends_picking() {
    let (mut browser, tab) = editing();
    browser.send(TweakCommand::StartPicking);
    browser.load(tab, "https://example.com/next", "");
    assert!(!editor(&browser).picking);
}

#[test]
fn an_element_picked_when_nobody_asked_is_ignored() {
    let (mut browser, tab) = editing();
    browser.report(EngineEvent::ElementPicked {
        tab,
        selector: Some("body".into()),
    });
    assert!(edited(&browser).hidden.is_empty());
}

#[test]
fn a_selector_that_would_escape_the_style_sheet_is_refused() {
    let (mut browser, tab) = editing();
    browser.send(TweakCommand::StartPicking);
    browser.report(EngineEvent::ElementPicked {
        tab,
        selector: Some("a{} body".into()),
    });
    assert!(edited(&browser).hidden.is_empty());
}

#[test]
fn a_hidden_element_is_shown_again() {
    let mut browser = with_tweaks(vec![Tweak {
        hidden: vec![".ad".into(), "#banner".into()],
        ..Tweak::new(TweakId(11), "example.com")
    }]);
    let tab = browser.open(SITE);
    browser.send(TweakCommand::Edit(tab));
    browser.send(TweakCommand::Unhide(".ad".into()));
    assert_eq!(edited(&browser).hidden, ["#banner"]);
}

#[test]
fn an_element_picked_twice_is_listed_once() {
    let (mut browser, tab) = editing();
    browser.send(TweakCommand::StartPicking);
    for selector in ["div.advert", "#banner", "div.advert"] {
        let selector = Some(selector.into());
        browser.report(EngineEvent::ElementPicked { tab, selector });
    }
    assert_eq!(edited(&browser).hidden, ["div.advert", "#banner"]);
}
