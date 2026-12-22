//! Links from other applications.

use super::*;
use solstice_application::features::routing::RoutingCommand;
use solstice_domain::ids::SpaceId;
use solstice_domain::routing::{MatchKind, RouteTarget};
use solstice_domain::settings::ExternalLinkTarget;

pub(super) fn with_rules(patterns: &[&str]) -> Browser {
    let mut browser = settings_page(SettingsSection::Links);
    for pattern in patterns {
        browser.send(RoutingCommand::Add {
            kind: MatchKind::Host,
            pattern: (*pattern).into(),
            target: RouteTarget::MiniWindow,
        });
    }
    browser
}

fn patterns(screen: &Screen) -> Vec<&str> {
    let rules = screen.state().state().rules.iter();
    rules.map(|rule| rule.pattern.as_str()).collect()
}

#[test]
fn links_of_other_applications_open_where_chosen() {
    let mut screen = page(SettingsSection::Links);
    let places = role(Role::RadioGroup).named("Links from other applications");
    let here = role(Role::RadioButton)
        .named("Current space")
        .within(places);
    screen.click(here);
    let target = settings(&screen).external_links;
    assert_eq!(target, ExternalLinkTarget::ActiveSpace);
}

#[test]
fn a_rule_is_written_in_its_form() {
    let mut screen = page(SettingsSection::Links);
    assert!(is_said(&screen, "No rule yet"));
    screen.click(button("New rule"));
    screen.settle();
    assert!(!is_said(&screen, "No rule yet"));
    assert!(screen.is_focused(field("What to look for")));
    screen.type_text("/meetings/");
    choose(&mut screen, "When", "The address contains");
    choose(&mut screen, "Open in", "Current space");
    screen.click(button("Add"));
    screen.settle();
    let rule = &screen.state().state().rules[0];
    assert_eq!(rule.kind, MatchKind::Contains);
    assert_eq!(rule.pattern, "/meetings/");
    assert_eq!(rule.target, RouteTarget::ActiveSpace);
    assert!(!screen.exists(role(Role::Form)));
}

#[test]
fn a_rule_that_cannot_work_is_not_saved_and_says_why() {
    let mut screen = page(SettingsSection::Links);
    screen.click(button("New rule"));
    screen.settle();
    screen.type_text("not a site");
    screen.press_key(Key::Enter);
    screen.settle();
    assert!(is_said(&screen, "This is not the name of a site."));
    assert!(patterns(&screen).is_empty());
}

#[test]
fn a_rule_is_changed_in_the_place_of_its_row() {
    let mut screen = shown(with_rules(&["one.example", "two.example"]));
    screen.click(button("Edit one.example"));
    screen.settle();
    fill(&mut screen, "What to look for", "three.example");
    screen.press_key(Key::Enter);
    screen.settle();
    assert_eq!(patterns(&screen), ["three.example", "two.example"]);
}

#[test]
fn a_rule_rests_without_being_lost() {
    let mut screen = shown(with_rules(&["one.example"]));
    let on = role(Role::Switch).named("Use the rule for one.example");
    screen.click(on.clone());
    screen.settle();
    assert_eq!(screen.find(on).checked, Some(false));
    assert!(!screen.state().state().rules[0].enabled);
}

#[test]
fn rules_are_put_in_order_and_removed_from_their_menu() {
    let mut screen = shown(with_rules(&["one.example", "two.example", "three.example"]));
    choose_in_menu(&mut screen, "three.example", "Move up");
    assert_eq!(
        patterns(&screen),
        ["one.example", "three.example", "two.example"]
    );
    choose_in_menu(&mut screen, "one.example", "Move down");
    assert_eq!(
        patterns(&screen),
        ["three.example", "one.example", "two.example"]
    );
    choose_in_menu(&mut screen, "one.example", "Remove");
    assert_eq!(patterns(&screen), ["three.example", "two.example"]);
}

#[test]
fn a_rule_that_leads_nowhere_says_why() {
    let mut browser = with_rules(&["one.example", "two.example"]);
    browser.arrange(|state| {
        state.rules[0].target = RouteTarget::Space(SpaceId(9_999));
        state.rules[1].kind = MatchKind::Regex;
        state.rules[1].pattern = "(".into();
    });
    let screen = shown(browser);
    assert!(is_said(&screen, "The space of this rule was deleted"));
    assert!(is_said(&screen, "This expression cannot be read."));
}
