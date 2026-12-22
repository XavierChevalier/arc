//! The answers given to the sites that asked for something, wherever they were given.

use super::*;
use solstice_application::features::permissions::SiteCommand;
use solstice_application::features::prompts::{Answer, PromptCommand};
use solstice_application::features::spaces::ProfileCommand;
use solstice_application::features::windows::WindowCommand;
use solstice_application::ports::engine::{EngineEvent, RequestId};
use solstice_domain::ids::ProfileId;
use solstice_domain::permissions::{PermissionDecision, PermissionKind};

const MAPS: &str = "https://maps.example";

fn answers(browser: &mut Browser, profile: ProfileId, given: &[(&str, PermissionKind, bool)]) {
    browser.arrange(|state| {
        for (origin, permission, allowed) in given {
            let decision = if *allowed {
                PermissionDecision::Allow
            } else {
                PermissionDecision::Deny
            };
            let kept = state.grants.set(profile, origin, *permission, decision);
            kept.unwrap();
        }
    });
}

fn profile(browser: &Browser) -> ProfileId {
    browser.state().workspace.profiles()[0].id
}

/// The settings once two sites have had their answers.
pub(super) fn answered() -> Browser {
    let mut browser = settings_page(SettingsSection::Privacy);
    let profile = profile(&browser);
    let given = [
        (MAPS, PermissionKind::Geolocation, true),
        (MAPS, PermissionKind::Notifications, false),
        ("https://call.example", PermissionKind::Camera, true),
    ];
    answers(&mut browser, profile, &given);
    browser
}

fn answer_to(site_and_permission: &str) -> Query {
    role(Role::ComboBox).named(site_and_permission)
}

fn is_listed(screen: &Screen, site: &str) -> bool {
    screen.exists(role(Role::ListItem).named(site))
}

#[test]
fn the_answers_given_to_every_site_are_listed() {
    let screen = shown(answered());
    for (name, answer) in [
        ("maps.example: Location", "Allow"),
        ("maps.example: Notifications", "Refuse"),
        ("call.example: Camera", "Allow"),
    ] {
        let told = screen.find(answer_to(name)).value;
        assert_eq!(told.as_deref(), Some(answer), "{name}");
    }
}

#[test]
fn a_site_shown_inside_another_one_is_listed_under_its_own_name() {
    let mut browser = Browser::new();
    let tab = browser.open("https://news.example/");
    browser.report(EngineEvent::PermissionAsked {
        request: RequestId(1),
        tab,
        origin: "https://widget.example".into(),
        permissions: vec![PermissionKind::StorageAccess],
        user_gesture: true,
    });
    let prompt = browser.state().prompt_for(tab).unwrap().id;
    let answer = Answer::AcceptAlways;
    browser.send(PromptCommand { prompt, answer });
    browser.send(SettingsCommand::Open(SettingsSection::Privacy));
    let screen = shown(browser);
    assert!(screen.exists(answer_to("widget.example: Cookies in other sites")));
}

#[test]
fn an_answer_is_changed_from_the_settings() {
    let mut screen = shown(answered());
    choose(&mut screen, "maps.example: Location", "Refuse");
    let refuse = SiteCommand::SetPermission {
        profile: profile(screen.state()),
        origin: MAPS.into(),
        permission: PermissionKind::Geolocation,
        decision: Some(PermissionDecision::Deny),
    };
    assert_eq!(screen.messages(), [refuse.into()]);
    let told = screen.find(answer_to("maps.example: Location")).value;
    assert_eq!(told.as_deref(), Some("Refuse"));
}

#[test]
fn a_site_that_will_ask_again_leaves_the_list() {
    let mut screen = shown(answered());
    assert!(is_listed(&screen, "call.example"));
    choose(&mut screen, "call.example: Camera", "Ask");
    assert!(!is_listed(&screen, "call.example"));
    assert!(is_listed(&screen, "maps.example"));
}

#[test]
fn everything_answered_to_a_site_is_forgotten_at_once() {
    let mut screen = shown(answered());
    screen.click(button("Forget the answers given to maps.example"));
    screen.settle();
    assert!(!is_listed(&screen, "maps.example"));
    assert!(screen.exists(answer_to("call.example: Camera")));
}

#[test]
fn the_list_says_when_no_site_was_answered() {
    let words = "No site has been given an answer to remember.";
    assert!(is_said(&page(SettingsSection::Privacy), words));
    assert!(!is_said(&shown(answered()), words));
}

#[test]
fn the_same_site_in_two_profiles_is_told_apart() {
    let mut browser = answered();
    let name = "Work".into();
    browser.send(ProfileCommand::Create { name });
    let work = browser.state().workspace.profiles()[1].id;
    let given = [("https://call.example", PermissionKind::Camera, false)];
    answers(&mut browser, work, &given);
    let mut screen = shown(browser);
    let of_work = role(Role::ListItem).named("call.example, Work");
    screen.click(button("Forget the answers given to call.example").within(of_work));
    screen.settle();
    let grants = &screen.state().state().grants;
    assert_eq!(grants.for_profile(work).count(), 0);
    assert_eq!(grants.for_profile(profile(screen.state())).count(), 3);
}

#[test]
fn a_private_window_lists_what_was_answered_in_it_and_nothing_else() {
    let mut browser = answered();
    browser.send(WindowCommand::NewPrivate);
    let private = browser.state().active_profile(browser.window()).unwrap();
    let given = [("https://secret.example", PermissionKind::Camera, true)];
    answers(&mut browser, private, &given);
    browser.send(SettingsCommand::Open(SettingsSection::Privacy));
    let screen = shown(browser);
    assert!(screen.exists(answer_to("secret.example: Camera")));
    assert!(!is_listed(&screen, "maps.example"));
}
