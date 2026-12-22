//! Where links go: rules, and addresses given by other applications.

#![expect(
    clippy::unwrap_used,
    reason = "a test that goes wrong should stop at once"
)]

use super::tabs::add_space;
use solstice_application::effect::WindowRequest;
use solstice_application::features::routing::RoutingCommand;
use solstice_application::features::toasts::{Message, Offer, Problem, ToastCommand};
use solstice_application::features::windows::WindowCommand;
use solstice_application::ports::system::SystemEvent;
use solstice_application::state::WindowKind;
use solstice_application::{Documents, Effect};
use solstice_domain::ids::{RuleId, SpaceId};
use solstice_domain::routing::{MatchKind, RouteTarget, RoutingRule};
use solstice_domain::settings::ExternalLinkTarget;
use solstice_testkit::browser::{Browser, START, boot_with};

const LINK: &str = "https://link.example/";

fn receive(browser: &mut Browser, addresses: &[&str]) {
    let addresses = addresses.iter().map(|address| (*address).into()).collect();
    browser.system(SystemEvent::AddressesReceived(addresses));
}

fn add_rule(browser: &mut Browser, pattern: &str, target: RouteTarget) {
    let (kind, pattern) = (MatchKind::Host, pattern.into());
    browser.send(RoutingCommand::Add {
        kind,
        pattern,
        target,
    });
}

fn rules(browser: &Browser) -> Vec<(RuleId, String)> {
    let rules = browser.state().rules.iter();
    rules.map(|rule| (rule.id, rule.pattern.clone())).collect()
}

fn shown(browser: &Browser) -> String {
    let window = browser.window();
    let tab = browser.state().active_tab(window).unwrap();
    browser.engine().page(tab).unwrap().url.clone()
}

fn prefer_active_space(browser: &mut Browser) {
    browser.arrange(|state| state.settings.external_links = ExternalLinkTarget::ActiveSpace);
}

#[test]
fn a_link_from_another_application_opens_in_a_mini_window() {
    let mut browser = Browser::new();
    receive(&mut browser, &[LINK]);
    assert_eq!(browser.window().kind, WindowKind::Mini);
    assert_eq!(shown(&browser), LINK);
}

#[test]
fn links_open_in_the_current_space_when_the_user_prefers() {
    let mut browser = Browser::new();
    prefer_active_space(&mut browser);
    receive(&mut browser, &[LINK]);
    assert_eq!(browser.window().kind, WindowKind::Main);
    assert_eq!(shown(&browser), LINK);
}

#[test]
fn a_link_from_outside_never_joins_private_tabs() {
    for in_space in [true, false] {
        let mut browser = Browser::new();
        if in_space {
            prefer_active_space(&mut browser);
        }
        browser.send(WindowCommand::NewPrivate);
        receive(&mut browser, &[LINK]);
        assert_ne!(browser.window().kind, WindowKind::Private);
        assert_eq!(shown(&browser), LINK);
        let tab = browser.state().active_tab(browser.window()).unwrap();
        assert!(!browser.state().page(tab).unwrap().is_private());
    }
}

#[test]
fn a_rule_sends_a_site_to_its_space_and_a_message_leads_there() {
    let mut browser = Browser::new();
    let home = browser.window().space;
    let work = add_space(&mut browser, "Work", true);
    add_rule(&mut browser, "link.example", RouteTarget::Space(work));
    receive(&mut browser, &[LINK]);
    assert_eq!(browser.window().space, home);
    assert_eq!(
        browser.state().workspace.space(work).unwrap().today.len(),
        1
    );
    let toast = browser.window().toasts[0].clone();
    let space = "Work".into();
    assert_eq!(toast.message, Message::LinkOpenedIn { space });
    assert_eq!(toast.offer.as_ref().unwrap().0, Offer::Show);
    browser.send(ToastCommand::Act(toast.id));
    assert_eq!(browser.window().space, work);
    assert_eq!(shown(&browser), LINK);
}

#[test]
fn a_link_for_the_space_on_screen_needs_no_message() {
    let mut browser = Browser::new();
    let home = browser.window().space;
    add_rule(&mut browser, "link.example", RouteTarget::Space(home));
    receive(&mut browser, &[LINK]);
    assert_eq!(shown(&browser), LINK);
    assert_eq!(browser.window().toasts, []);
}

#[test]
fn a_rule_for_a_space_that_is_gone_is_as_if_there_were_none() {
    let mut browser = Browser::new();
    add_rule(
        &mut browser,
        "link.example",
        RouteTarget::Space(SpaceId(9_999)),
    );
    receive(&mut browser, &[LINK]);
    assert_eq!(browser.window().kind, WindowKind::Mini);
    assert_eq!(shown(&browser), LINK);
}

#[test]
fn only_the_web_and_files_come_from_outside() {
    for url in [
        "solstice://settings/",
        "javascript:alert(1)",
        "mailto:a@b.example",
        "",
        "hello",
    ] {
        let mut browser = Browser::new();
        receive(&mut browser, &[url]);
        assert_eq!(browser.state().windows.len(), 1, "{url}");
        assert_eq!(browser.active_tab(), None, "{url}");
        let refused = Message::Problem(Problem::AddressRefused);
        assert_eq!(browser.window().toasts[0].message, refused, "{url}");
    }
    let mut browser = Browser::new();
    receive(&mut browser, &["file:///home/ada/notes.html"]);
    assert_eq!(shown(&browser), "file:///home/ada/notes.html");
}

#[test]
fn launching_the_browser_again_brings_its_window_to_the_front() {
    use solstice_application::Event;
    use solstice_application::event::WindowEvent;
    let mut browser = Browser::new();
    let window = browser.window_id();
    browser.handle(Event::Window(window, WindowEvent::Focused(false)));
    browser.take_effects();
    receive(&mut browser, &[]);
    let focus = Effect::Window(window, WindowRequest::Focus);
    assert_eq!(browser.take_effects(), [focus]);
}

#[test]
fn addresses_given_at_launch_are_opened() {
    let mut boot = boot_with(Documents::default());
    boot.addresses = vec![LINK.into()];
    let browser = Browser::boot(boot, START);
    assert_eq!(shown(&browser), LINK);
}

#[test]
fn a_rule_with_a_pattern_that_matches_nothing_is_refused() {
    let mut browser = Browser::new();
    let target = RouteTarget::ActiveSpace;
    for (kind, pattern) in [(MatchKind::Host, " "), (MatchKind::Regex, "(")] {
        let pattern = pattern.into();
        browser.send(RoutingCommand::Add {
            kind,
            pattern,
            target,
        });
    }
    assert_eq!(rules(&browser), []);
    add_rule(&mut browser, " link.example ", target);
    let (id, pattern) = rules(&browser).remove(0);
    assert_eq!(pattern, "link.example");
    browser.send(RoutingCommand::Update(RoutingRule {
        id,
        kind: MatchKind::Regex,
        pattern: "(".into(),
        target,
        enabled: true,
    }));
    assert_eq!(browser.state().rules[0].pattern, "link.example");
}

#[test]
fn rules_are_changed_moved_and_removed() {
    let mut browser = Browser::new();
    for pattern in ["a.example", "b.example", "c.example"] {
        add_rule(&mut browser, pattern, RouteTarget::ActiveSpace);
    }
    let names = |browser: &Browser| -> Vec<String> {
        rules(browser)
            .into_iter()
            .map(|(_, pattern)| pattern)
            .collect()
    };
    let rule = rules(&browser)[0].0;
    browser.send(RoutingCommand::Move { rule, index: 2 });
    assert_eq!(names(&browser), ["b.example", "a.example", "c.example"]);
    browser.send(RoutingCommand::Move {
        rule,
        index: usize::MAX,
    });
    assert_eq!(names(&browser), ["b.example", "c.example", "a.example"]);
    let mut changed = browser.state().rules[0].clone();
    changed.enabled = false;
    browser.send(RoutingCommand::Update(changed.clone()));
    assert_eq!(browser.documents().rules[0], changed);
    browser.send(RoutingCommand::Remove(changed.id));
    assert_eq!(names(&browser), ["c.example", "a.example"]);
}
