//! How large the sites are shown.

use super::PAGE;
use solstice_application::Command;
use solstice_application::features::browsing::PageCommand;
use solstice_application::features::spaces::{ProfileCommand, SpaceCommand};
use solstice_application::features::windows::WindowCommand;
use solstice_application::ports::engine::EngineEvent;
use solstice_application::state::Overlay;
use solstice_domain::ids::{ProfileId, TabId};
use solstice_domain::page::zoom_percent;
use solstice_testkit::browser::Browser;

const SAME_SITE: &str = "https://example.com/another?page=2";
const ELSEWHERE: &str = "https://other.example/";

fn send(browser: &mut Browser, tab: TabId, command: PageCommand) {
    browser.send(Command::Page(tab, command));
}

/// What the interface shows.
fn percent(browser: &Browser, tab: TabId) -> u32 {
    zoom_percent(browser.state().zoom(tab))
}

fn profile(browser: &Browser) -> ProfileId {
    let window = browser.window();
    browser.state().active_profile(window).unwrap()
}

/// What the engine was told about an address.
fn told(browser: &Browser, profile: ProfileId, address: &str) -> u32 {
    zoom_percent(browser.engine().zooms().factor(profile, address))
}

fn saved(browser: &Browser, profile: ProfileId, address: &str) -> u32 {
    zoom_percent(browser.documents().zooms.factor(profile, address))
}

#[test]
fn zoom_goes_by_steps_and_back_to_normal() {
    let mut browser = Browser::new();
    let tab = browser.open(PAGE);
    let profile = profile(&browser);
    let mut seen = Vec::new();
    for command in [
        PageCommand::ZoomIn,
        PageCommand::ZoomIn,
        PageCommand::ZoomOut,
        PageCommand::ZoomOut,
        PageCommand::ZoomOut,
        PageCommand::ResetZoom,
    ] {
        send(&mut browser, tab, command);
        seen.push(percent(&browser, tab));
        assert_eq!(told(&browser, profile, PAGE), percent(&browser, tab));
    }
    assert_eq!(seen, [110, 125, 110, 100, 90, 100]);
}

#[test]
fn the_tabs_of_a_site_are_shown_at_one_size() {
    let mut browser = Browser::new();
    let first = browser.open(PAGE);
    send(&mut browser, first, PageCommand::ZoomIn);
    let second = browser.open(SAME_SITE);
    assert_eq!(percent(&browser, second), 110);
    send(&mut browser, second, PageCommand::ZoomIn);
    assert_eq!(percent(&browser, first), 125);
}

#[test]
fn a_tab_that_goes_to_another_site_takes_the_size_of_that_site() {
    let mut browser = Browser::new();
    let tab = browser.open(PAGE);
    send(&mut browser, tab, PageCommand::ZoomIn);
    browser.load(tab, ELSEWHERE, "Elsewhere");
    assert_eq!(percent(&browser, tab), 100);
    browser.load(tab, SAME_SITE, "Back");
    assert_eq!(percent(&browser, tab), 110);
}

#[test]
fn a_zoom_made_with_the_wheel_is_that_of_the_site() {
    let mut browser = Browser::new();
    let tab = browser.open(PAGE);
    let other = browser.open(SAME_SITE);
    browser.report(EngineEvent::ZoomChanged { tab, factor: 1.5 });
    assert_eq!(percent(&browser, other), 150);
    // The keyboard goes on from there.
    send(&mut browser, tab, PageCommand::ZoomIn);
    assert_eq!(percent(&browser, tab), 175);
}

#[test]
fn each_profile_has_its_own_zooms() {
    let mut browser = Browser::new();
    let tab = browser.open(PAGE);
    send(&mut browser, tab, PageCommand::ZoomIn);
    let personal = profile(&browser);
    browser.send(ProfileCommand::Create {
        name: "Work".into(),
    });
    let work = browser.state().workspace.profiles()[1].id;
    browser.send(SpaceCommand::StartEditing(browser.window().space));
    let Some(Overlay::SpaceEditor(mut draft)) = browser.window().overlay.clone() else {
        panic!("the space is being edited");
    };
    draft.profile = work;
    browser.send(SpaceCommand::Draft(draft));
    browser.send(SpaceCommand::SaveDraft);
    assert_eq!(percent(&browser, tab), 100);
    send(&mut browser, tab, PageCommand::ZoomOut);
    assert_eq!(told(&browser, personal, PAGE), 110);
    assert_eq!(told(&browser, work, PAGE), 90);
}

#[test]
fn a_zoom_comes_back_with_the_next_launch() {
    let mut browser = Browser::new();
    let tab = browser.open(PAGE);
    send(&mut browser, tab, PageCommand::ZoomIn);
    let profile = profile(&browser);
    let mut browser = browser.relaunch();
    // Known to the engine before any page opens: nobody sees the site change size.
    assert_eq!(told(&browser, profile, PAGE), 110);
    let tab = browser.open(SAME_SITE);
    assert_eq!(percent(&browser, tab), 110);
}

#[test]
fn a_zoom_made_in_a_private_window_is_written_nowhere_and_ends_with_it() {
    let mut browser = Browser::new();
    browser.open(PAGE);
    let usual = profile(&browser);
    browser.send(WindowCommand::NewPrivate);
    let tab = browser.open(PAGE);
    let private = profile(&browser);
    send(&mut browser, tab, PageCommand::ZoomIn);
    assert_eq!(told(&browser, private, PAGE), 110);
    assert_eq!(told(&browser, usual, PAGE), 100);
    assert_eq!(saved(&browser, private, PAGE), 100);

    browser.send(WindowCommand::Close);
    assert_eq!(told(&browser, private, PAGE), 100);
}
