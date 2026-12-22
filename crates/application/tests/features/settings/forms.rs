//! What is typed in the settings page before it is saved.

use super::*;
use solstice_application::features::library::Clearing;
use solstice_application::features::settings::{RuleDraft, RuleForm};
use solstice_domain::ids::RuleId;
use solstice_domain::library::TimeRange;
use solstice_domain::routing::{MatchKind, PatternError, RouteTarget, RoutingRule};

fn rule_form(browser: &Browser) -> Option<&RuleForm> {
    browser.state().settings_form.rule.as_ref()
}

fn typed(kind: MatchKind, pattern: &str) -> SettingsCommand {
    SettingsCommand::DraftRule(RuleDraft {
        kind,
        pattern: pattern.into(),
        target: RouteTarget::MiniWindow,
    })
}

#[test]
fn a_new_rule_leads_to_the_space_the_user_is_in() {
    let mut browser = Browser::new();
    browser.send(SettingsCommand::EditRule(None));
    let here = browser.window().space;
    let form = rule_form(&browser).unwrap();
    assert_eq!(form.draft.target, RouteTarget::Space(here));
    assert_eq!(form.draft.pattern, "");
}

#[test]
fn a_rule_is_changed_from_what_it_is() {
    let mut browser = Browser::new();
    let rule = RoutingRule {
        id: RuleId(4),
        kind: MatchKind::Prefix,
        pattern: "https://git.example/".into(),
        target: RouteTarget::ActiveSpace,
        enabled: true,
    };
    browser.arrange(|state| *state.rules = vec![rule.clone()]);
    browser.send(SettingsCommand::EditRule(Some(rule.id)));
    let draft = &rule_form(&browser).unwrap().draft;
    assert_eq!((draft.kind, &draft.pattern), (rule.kind, &rule.pattern));
    browser.send(SettingsCommand::EditRule(Some(RuleId(99))));
    assert_eq!(rule_form(&browser), None, "it was just removed");
}

#[test]
fn a_pattern_that_cannot_work_is_explained_until_it_is_corrected() {
    let mut browser = Browser::new();
    browser.send(SettingsCommand::EditRule(None));
    browser.send(typed(MatchKind::Host, "not a site"));
    assert_eq!(rule_form(&browser).unwrap().problem, None, "still typing");
    browser.send(SettingsCommand::SaveRule);
    let problem = rule_form(&browser).unwrap().problem.clone();
    assert_eq!(problem, Some(PatternError::NotAHost));
    browser.send(typed(MatchKind::Host, "git.example"));
    assert_eq!(rule_form(&browser).unwrap().problem, None);
    browser.send(SettingsCommand::SaveRule);
    assert_eq!(rule_form(&browser), None);
}

#[test]
fn a_saved_rule_joins_the_others() {
    let mut browser = Browser::new();
    browser.send(SettingsCommand::EditRule(None));
    browser.send(typed(MatchKind::Host, "git.example"));
    browser.send(SettingsCommand::SaveRule);
    let rule = browser.state().rules[0].clone();
    assert_eq!(rule.pattern, "git.example");
    browser.send(SettingsCommand::EditRule(Some(rule.id)));
    browser.send(typed(MatchKind::Host, "code.example"));
    browser.send(SettingsCommand::SaveRule);
    assert_eq!(browser.state().rules.len(), 1);
    assert_eq!(browser.state().rules[0].pattern, "code.example");
}

#[test]
fn a_profile_needs_a_name() {
    let mut browser = Browser::new();
    browser.send(SettingsCommand::EditProfile(None));
    browser.send(SettingsCommand::DraftProfile("  ".into()));
    browser.send(SettingsCommand::SaveProfile);
    let form = &browser.state().settings_form.profile;
    assert!(form.is_some(), "still waiting for a name");
    browser.send(SettingsCommand::DraftProfile("Work".into()));
    browser.send(SettingsCommand::SaveProfile);
    assert_eq!(browser.state().settings_form.profile, None);
}

#[test]
fn a_named_profile_is_created_then_renamed() {
    let mut browser = Browser::new();
    let mut save = |command, name: &str| {
        browser.send(command);
        browser.send(SettingsCommand::DraftProfile(name.into()));
        browser.send(SettingsCommand::SaveProfile);
        browser
            .state()
            .workspace
            .profiles()
            .last()
            .cloned()
            .unwrap()
    };
    let created = save(SettingsCommand::EditProfile(None), "Work");
    assert_eq!(created.name, "Work");
    let renamed = save(SettingsCommand::EditProfile(Some(created.id)), "Studio");
    assert_eq!((renamed.id, renamed.name.as_str()), (created.id, "Studio"));
}

#[test]
fn a_site_can_be_left_out_of_the_blocking_from_its_address() {
    let mut browser = Browser::new();
    let typed = "https://www.shop.example/basket?id=4";
    browser.send(SettingsCommand::DraftException(typed.into()));
    browser.send(SettingsCommand::AddException);
    let exceptions = &settings(&browser).tracker_exceptions;
    assert_eq!(exceptions, &["www.shop.example"]);
    assert_eq!(browser.state().settings_form.exception.text, "");
}

#[test]
fn words_that_are_not_a_site_stay_in_the_field() {
    let mut browser = Browser::new();
    browser.send(SettingsCommand::DraftException("not a site".into()));
    assert!(!browser.state().settings_form.exception.refused);
    browser.send(SettingsCommand::AddException);
    let form = &browser.state().settings_form.exception;
    assert!(form.refused);
    assert_eq!(form.text, "not a site");
    assert!(settings(&browser).tracker_exceptions.is_empty());
    browser.send(SettingsCommand::DraftException("not a".into()));
    assert!(!browser.state().settings_form.exception.refused);
}

#[test]
fn clearing_does_not_sign_out_of_sites_unless_asked() {
    let mut browser = Browser::new();
    let first = browser.state().settings_form.clearing();
    assert!(first.history && !first.site_data);
    let chosen = Clearing {
        range: TimeRange::All,
        site_data: true,
        ..first
    };
    browser.send(SettingsCommand::ChooseClearing(chosen));
    assert_eq!(browser.state().settings_form.clearing(), chosen);
}

#[test]
fn clearing_begins_with_what_signs_out_of_nowhere() {
    let browser = Browser::new();
    let proposed = browser.state().settings_form.clearing();
    assert!(proposed.history && proposed.cache && !proposed.site_data);
}
