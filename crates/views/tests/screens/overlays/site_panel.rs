//! What is known of the site on screen, and what it may do.

#![expect(
    clippy::expect_used,
    reason = "a test that goes wrong should stop at once"
)]

use super::is_inside;
use crate::stage::situations::{STORY, on_page, on_window, reading};
use crate::support::{Screen, screen};
use solstice_application::Command;
use solstice_application::features::permissions::SiteCommand;
use solstice_application::features::tabs::TabCommand;
use solstice_application::features::tweaks::TweakCommand;
use solstice_application::state::WindowKind;
use solstice_domain::ids::{IdSequence, ProfileId};
use solstice_domain::page::ConnectionSecurity;
use solstice_domain::permissions::{PermissionDecision, PermissionKind};
use solstice_domain::workspace::{ArchiveAfter, NewSpace};
use solstice_testkit::browser::Browser;
use solstice_ui::prelude::{Key, Role};
use solstice_ui::testing::{Query, button, label, role};

const ORIGIN: &str = "https://example.com";

fn panel() -> Query {
    role(Role::Dialog).containing("About ")
}

fn opened(mut browser: Browser) -> Screen {
    browser.send(SiteCommand::TogglePanel);
    let mut screen = screen(browser);
    screen.settle();
    screen
}

/// The profile of the page on screen.
fn profile(browser: &Browser) -> ProfileId {
    let profile = browser.state().active_profile(browser.window());
    profile.expect("the profile of the space")
}

/// The camera is allowed and notifications are refused.
pub(super) fn answered() -> Browser {
    let (mut browser, _) = reading();
    let profile = profile(&browser);
    let answers = [
        (PermissionKind::Camera, PermissionDecision::Allow),
        (PermissionKind::Notifications, PermissionDecision::Deny),
    ];
    browser.arrange(|state| {
        for (permission, decision) in answers {
            let kept = state.grants.set(profile, STORY, permission, decision);
            kept.expect("a permission that can be remembered");
        }
    });
    browser
}

fn answer_to(name: &str) -> Query {
    role(Role::ComboBox).named(name).within(panel())
}

#[test]
fn it_says_how_safe_the_connection_is() {
    let expected = [
        (ConnectionSecurity::Secure, "Private connection"),
        (ConnectionSecurity::Insecure, "Exposed connection"),
        (ConnectionSecurity::Broken, "Certificate refused"),
        (
            ConnectionSecurity::Local,
            "On your computer or your network",
        ),
    ];
    for (security, words) in expected {
        let (mut browser, tab) = reading();
        on_page(&mut browser, tab, |page| page.security = security);
        let screen = opened(browser);
        assert!(screen.exists(label(words).within(panel())), "{words}");
    }
}

#[test]
fn it_counts_what_was_blocked_on_the_page() {
    let expected = [
        (0, "Nothing blocked on this page"),
        (1, "1 request blocked on this page"),
        (14, "14 requests blocked on this page"),
    ];
    for (count, words) in expected {
        let (mut browser, tab) = reading();
        on_page(&mut browser, tab, |page| page.blocked_requests = count);
        assert!(opened(browser).exists(words), "{words}");
    }
}

#[test]
fn protection_is_switched_off_for_this_site_only() {
    let (browser, _) = reading();
    let mut screen = opened(browser);
    let switch = role(Role::Switch).named("Block trackers").within(panel());
    assert_eq!(screen.find(&switch).checked, Some(true));
    screen.click(&switch);
    screen.advance(1_000.0);
    let host = "example.com".to_owned();
    let off = SiteCommand::SetProtection { host, on: false };
    assert_eq!(screen.messages(), [Command::from(off)]);
    assert_eq!(screen.find(&switch).checked, Some(false));
    assert!(screen.exists("Off for this site"));
    assert!(screen.state().state().settings.block_trackers);
}

#[test]
fn protection_that_is_off_everywhere_cannot_be_switched_here() {
    let (mut browser, _) = reading();
    browser.arrange(|state| state.settings.block_trackers = false);
    let screen = opened(browser);
    let switch = screen.find(role(Role::Switch).named("Block trackers").within(panel()));
    assert!(switch.disabled && switch.checked == Some(false));
    assert!(screen.exists("Off in the settings"));
}

#[test]
fn the_answers_given_to_the_site_are_listed() {
    let screen = opened(answered());
    let camera = screen.find(answer_to("Camera"));
    let notifications = screen.find(answer_to("Notifications"));
    assert_eq!(camera.value.as_deref(), Some("Allow"));
    assert_eq!(notifications.value.as_deref(), Some("Refuse"));
    assert!(!screen.exists(answer_to("Microphone")));
}

#[test]
fn the_answers_of_another_site_or_profile_are_not() {
    let (mut browser, _) = reading();
    let ours = profile(&browser);
    let allow = PermissionDecision::Allow;
    browser.arrange(|state| {
        let camera = PermissionKind::Camera;
        let elsewhere = state
            .grants
            .set(ours, "https://other.example", camera, allow);
        elsewhere.unwrap();
        let by_other = state.grants.set(ProfileId(9_999), ORIGIN, camera, allow);
        by_other.unwrap();
    });
    let screen = opened(browser);
    assert!(!screen.exists(answer_to("Camera")));
    assert!(screen.exists("This site has not been given any answer."));
}

#[test]
fn a_mini_window_lists_the_answers_of_its_page_and_not_those_of_its_space() {
    let mut browser = answered();
    let tab = browser.active_tab();
    on_window(&mut browser, |window| {
        window.kind = WindowKind::Mini;
        window.mini_tab = tab;
    });
    let id = browser.window_id();
    browser.arrange(|state| {
        let mut ids = IdSequence::default();
        ids.skip_past(20_000);
        let work = state
            .workspace
            .create_profile(&mut ids, "Work", ArchiveAfter::default());
        let usual = &state.workspace.spaces()[0];
        let office = NewSpace {
            name: "Office".into(),
            icon: usual.icon.clone(),
            theme: usual.theme.clone(),
            profile: work.expect("a profile"),
        };
        let office = state.workspace.create_space(&mut ids, office);
        if let Some(window) = state.windows.get_mut(&id) {
            window.space = office.expect("a space");
        }
    });
    assert!(opened(browser).exists(answer_to("Camera")));
}

#[test]
fn an_answer_can_be_changed() {
    let mut screen = opened(answered());
    screen.click(answer_to("Camera"));
    screen.settle();
    screen.click(role(Role::ListBoxOption).named("Refuse"));
    let refuse = SiteCommand::SetPermission {
        profile: profile(screen.state()),
        origin: ORIGIN.into(),
        permission: PermissionKind::Camera,
        decision: Some(PermissionDecision::Deny),
    };
    assert_eq!(screen.messages(), [Command::from(refuse)]);
    screen.settle();
    let now = screen.find(answer_to("Camera"));
    assert_eq!(now.value.as_deref(), Some("Refuse"));
}

#[test]
fn a_site_whose_answer_is_forgotten_will_ask_again() {
    let mut screen = opened(answered());
    screen.click(answer_to("Camera"));
    screen.settle();
    screen.click(role(Role::ListBoxOption).named("Ask"));
    screen.settle();
    assert!(!screen.exists(answer_to("Camera")));
    assert!(screen.exists(answer_to("Notifications")));
}

#[test]
fn every_answer_can_be_forgotten_at_once() {
    let mut screen = opened(answered());
    screen.click(button("Forget these answers"));
    let forget = SiteCommand::ResetPermissions {
        profile: profile(screen.state()),
        origin: ORIGIN.into(),
    };
    assert_eq!(screen.messages(), [Command::from(forget)]);
    screen.settle();
    assert!(!screen.exists(answer_to("Notifications")));
    assert!(!screen.exists(button("Forget these answers")));
}

#[test]
fn it_leads_to_the_answers_given_to_every_site() {
    for browser in [answered(), reading().0] {
        let mut screen = opened(browser);
        screen.click(button("Answers to every site").within(panel()));
        assert_eq!(
            screen.messages(),
            [Command::from(SiteCommand::ReviewAnswers)]
        );
        screen.settle();
        assert!(!screen.exists(panel()));
    }
}

#[test]
fn it_copies_the_address_tweaks_the_site_and_clears_its_data() {
    let (_, tab) = reading();
    let expected = [
        ("Copy address", Command::from(TabCommand::CopyAddress(tab))),
        ("Tweak this site", TweakCommand::Edit(tab).into()),
        (
            "Clear data of this site",
            SiteCommand::ClearData(ORIGIN.into()).into(),
        ),
    ];
    for (name, command) in expected {
        let mut screen = opened(reading().0);
        screen.click(button(name).within(panel()));
        assert_eq!(screen.messages(), [command], "{name}");
    }
}

#[test]
fn it_closes_by_escape_or_by_a_press_elsewhere() {
    let ways: [fn(&mut Screen); 2] = [
        |screen| {
            screen.press_key(Key::Escape);
        },
        |screen| screen.click_at(900.0, 600.0),
    ];
    for leave in ways {
        let mut screen = opened(reading().0);
        leave(&mut screen);
        assert_eq!(screen.messages(), [Command::from(SiteCommand::TogglePanel)]);
        screen.settle();
        assert!(!screen.exists(panel()));
    }
}

#[test]
fn the_keyboard_goes_to_the_panel_and_stays_there() {
    let mut screen = opened(answered());
    let around = screen.bounds(panel());
    for _ in 0..12 {
        screen.press_key(Key::Tab);
        let focused = screen.focused().unwrap();
        assert!(is_inside(focused.bounds, around), "{}", focused.name);
    }
}
