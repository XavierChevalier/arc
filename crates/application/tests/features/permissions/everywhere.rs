//! The answers given to every site, whatever is on screen.

use super::{ORIGIN, PAGE, on_page};
use solstice_application::features::permissions::SiteCommand;
use solstice_application::features::spaces::ProfileCommand;
use solstice_application::internal_page::{InternalPage, SettingsSection};
use solstice_domain::ids::ProfileId;
use solstice_domain::permissions::{PermissionDecision, PermissionKind};
use solstice_testkit::browser::Browser;

fn answer(browser: &Browser, profile: ProfileId, origin: &str) -> Option<PermissionDecision> {
    let grants = &browser.state().grants;
    let camera = grants
        .for_origin(profile, origin)
        .find(|grant| grant.permission == PermissionKind::Camera);
    camera.map(|grant| grant.decision)
}

/// The camera of a site is allowed in the profile on screen and in another one, on a page of
/// something else.
fn allowed_in_two_profiles() -> (Browser, [ProfileId; 2]) {
    let (mut browser, _) = on_page("https://news.example/");
    let name = "Work".into();
    browser.send(ProfileCommand::Create { name });
    let profiles = browser.state().workspace.profiles();
    let ids = [profiles[0].id, profiles[1].id];
    browser.arrange(|state| {
        for id in ids {
            let allow = PermissionDecision::Allow;
            let kept = state.grants.set(id, ORIGIN, PermissionKind::Camera, allow);
            kept.unwrap();
        }
    });
    (browser, ids)
}

#[test]
fn an_answer_is_changed_in_the_profile_it_was_given_in() {
    let (mut browser, [here, elsewhere]) = allowed_in_two_profiles();
    let change = |decision| SiteCommand::SetPermission {
        profile: elsewhere,
        origin: ORIGIN.into(),
        permission: PermissionKind::Camera,
        decision,
    };
    browser.send(change(Some(PermissionDecision::Deny)));
    let of = |browser: &Browser, profile| answer(browser, profile, ORIGIN);
    assert_eq!(of(&browser, elsewhere), Some(PermissionDecision::Deny));
    browser.send(change(None));
    assert_eq!(of(&browser, elsewhere), None);
    assert_eq!(of(&browser, here), Some(PermissionDecision::Allow));
}

#[test]
fn a_site_is_forgotten_in_one_profile_only() {
    let (mut browser, [here, elsewhere]) = allowed_in_two_profiles();
    browser.send(SiteCommand::ResetPermissions {
        profile: elsewhere,
        origin: ORIGIN.into(),
    });
    assert_eq!(answer(&browser, elsewhere, ORIGIN), None);
    assert!(answer(&browser, here, ORIGIN).is_some());
}

#[test]
fn the_panel_leaves_for_the_answers_given_to_every_site() {
    let (mut browser, _) = on_page(PAGE);
    browser.send(SiteCommand::TogglePanel);
    browser.send(SiteCommand::ReviewAnswers);
    assert_eq!(browser.window().overlay, None);
    let shown = browser.active_tab().unwrap();
    let privacy = InternalPage::Settings(SettingsSection::Privacy);
    assert_eq!(browser.state().internal_page(shown), Some(privacy));
}
