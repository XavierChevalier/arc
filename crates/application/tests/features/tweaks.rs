//! Restyling sites: the editor, the picker, and tweaks received from someone.

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    reason = "a test that goes wrong should stop at once"
)]

mod picking;
mod sharing;

use solstice_application::Documents;
use solstice_application::features::toasts::Message;
use solstice_application::features::tweaks::{TweakCommand, TweakEditor};
use solstice_application::ports::engine::{EngineEvent, EngineRequest};
use solstice_domain::ids::{TabId, TweakId};
use solstice_domain::theme::brand;
use solstice_domain::tweaks::Tweak;
use solstice_testkit::browser::Browser;

const SITE: &str = "https://example.com/";

fn with_tweaks(tweaks: Vec<Tweak>) -> Browser {
    Browser::with_documents(Documents {
        tweaks,
        ..Documents::default()
    })
}

fn hiding(id: u64, host: &str, selector: &str) -> Tweak {
    Tweak {
        hidden: vec![selector.into()],
        ..Tweak::new(TweakId(id), host)
    }
}

/// The site on screen, with the editor open on it.
fn editing() -> (Browser, TabId) {
    let mut browser = Browser::new();
    let tab = browser.open(SITE);
    browser.send(TweakCommand::Edit(tab));
    (browser, tab)
}

fn editor(browser: &Browser) -> &TweakEditor {
    browser.window().tweak_editor.as_ref().unwrap()
}

fn edited(browser: &Browser) -> &Tweak {
    let id = editor(browser).tweak;
    let tweaks = &browser.state().tweaks;
    tweaks.iter().find(|tweak| tweak.id == id).unwrap()
}

fn update(browser: &mut Browser, change: impl FnOnce(&mut Tweak)) {
    let mut tweak = edited(browser).clone();
    change(&mut tweak);
    browser.send(TweakCommand::Update(Box::new(tweak)));
}

fn injected_css(browser: &Browser) -> String {
    let injections = browser.engine().injections().iter();
    injections.map(|injection| injection.css.as_str()).collect()
}

fn injected_scripts(browser: &Browser) -> String {
    let injections = browser.engine().injections().iter();
    injections
        .map(|injection| injection.script.as_str())
        .collect()
}

fn engine_requests(browser: &mut Browser) -> Vec<EngineRequest> {
    browser.take_engine_requests()
}

fn last_message(browser: &Browser) -> Option<&Message> {
    browser.window().toasts.last().map(|toast| &toast.message)
}

#[test]
fn a_site_gets_a_tweak_when_its_editor_opens() {
    let mut browser = Browser::new();
    let tab = browser.open("https://www.example.com/articles");
    browser.send(TweakCommand::Edit(tab));
    assert_eq!(edited(&browser).host, "example.com");
    assert_eq!(editor(&browser).tab, tab);
}

#[test]
fn the_editor_opens_on_the_closest_tweak_of_the_site_even_disabled() {
    let mut off = hiding(12, "docs.example.com", ".ad");
    off.enabled = false;
    let mut browser = with_tweaks(vec![off, hiding(11, "example.com", ".ad")]);
    let tab = browser.open("https://docs.example.com/");
    browser.send(TweakCommand::Edit(tab));
    assert_eq!(editor(&browser).tweak, TweakId(12));
    assert_eq!(browser.state().tweaks.len(), 2);
}

#[test]
fn pages_without_a_site_cannot_be_restyled() {
    let mut browser = Browser::new();
    let tab = browser.open("solstice://settings/general");
    browser.send(TweakCommand::Edit(tab));
    assert_eq!(browser.window().tweak_editor, None);
    assert!(browser.state().tweaks.is_empty());
}

#[test]
fn a_change_is_applied_to_the_site_at_once_and_saved() {
    let (mut browser, _) = editing();
    update(&mut browser, |tweak| tweak.saturation = -1.0);
    assert!(injected_css(&browser).contains("saturate(0)"));
    assert_eq!(browser.documents().tweaks, **browser.state().tweaks);
}

#[test]
fn impossible_values_are_brought_back_in_range() {
    let (mut browser, _) = editing();
    update(&mut browser, |tweak| {
        tweak.contrast = 7.0;
        tweak.brightness = f32::NAN;
        tweak.font_scale = 0.0;
        tweak.hidden = vec!["p { } body".into(), ".ad".into()];
        tweak.host = "elsewhere.test".into();
    });
    let tweak = edited(&browser);
    assert!((tweak.contrast - 1.0).abs() < f32::EPSILON);
    assert!(tweak.brightness.abs() < f32::EPSILON);
    assert!((tweak.font_scale - 0.5).abs() < f32::EPSILON);
    assert_eq!(tweak.hidden, [".ad"]);
    assert_eq!(tweak.host, "example.com");
}

#[test]
fn a_tweak_is_turned_off_and_on() {
    let mut browser = with_tweaks(vec![hiding(11, "example.com", ".ad")]);
    browser.send(TweakCommand::Toggle(TweakId(11)));
    assert_eq!(injected_css(&browser), "");
    browser.send(TweakCommand::Toggle(TweakId(11)));
    assert!(injected_css(&browser).contains(".ad"));
}

#[test]
fn resetting_keeps_the_name_and_forgets_every_setting() {
    let (mut browser, _) = editing();
    update(&mut browser, |tweak| {
        tweak.name = "Calm".into();
        tweak.tint = Some(brand::TIDE);
        tweak.invert = true;
        tweak.css = "p { margin: 0 }".into();
    });
    let id = editor(&browser).tweak;
    browser.send(TweakCommand::Reset(id));
    let expected = Tweak {
        name: "Calm".into(),
        ..Tweak::new(id, "example.com")
    };
    assert_eq!(*edited(&browser), expected);
    assert!(browser.engine().injections().is_empty());
}

#[test]
fn deleting_the_edited_tweak_closes_the_editor() {
    let mut browser = with_tweaks(vec![hiding(11, "example.com", ".ad")]);
    let tab = browser.open(SITE);
    browser.send(TweakCommand::Edit(tab));
    browser.send(TweakCommand::Delete(TweakId(11)));
    assert_eq!(browser.window().tweak_editor, None);
    assert!(browser.state().tweaks.is_empty());
    assert!(browser.engine().injections().is_empty());
}

#[test]
fn a_tweak_that_changes_nothing_leaves_with_the_editor() {
    let (mut browser, tab) = editing();
    browser.send(TweakCommand::Close);
    assert_eq!(browser.window().tweak_editor, None);
    assert!(browser.state().tweaks.is_empty());

    browser.send(TweakCommand::Edit(tab));
    update(&mut browser, |tweak| tweak.invert = true);
    browser.send(TweakCommand::Close);
    assert_eq!(browser.state().tweaks.len(), 1);
}

#[test]
fn a_site_can_have_several_tweaks() {
    let (mut browser, tab) = editing();
    update(&mut browser, |tweak| tweak.invert = true);
    let first = editor(&browser).tweak;
    browser.send(TweakCommand::Add(tab));
    update(&mut browser, |tweak| tweak.saturation = -1.0);
    let second = editor(&browser).tweak;
    assert_ne!(first, second);
    assert_ne!(
        browser.state().tweaks[0].name,
        browser.state().tweaks[1].name
    );
    assert_eq!(browser.engine().injections().len(), 2);

    // Going from one to the other stays on the same page.
    browser.send(TweakCommand::EditTweak(first));
    assert_eq!((editor(&browser).tweak, editor(&browser).tab), (first, tab));
}

#[test]
fn a_tweak_from_the_library_opens_its_site() {
    let mut browser = with_tweaks(vec![hiding(11, "example.com", ".ad")]);
    browser.open("https://other.test/");
    browser.send(TweakCommand::EditTweak(TweakId(11)));
    let tab = browser.active_tab().unwrap();
    assert_eq!(browser.state().address(tab), Some("https://example.com/"));
    assert_eq!(
        (editor(&browser).tweak, editor(&browser).tab),
        (TweakId(11), tab)
    );
}

#[test]
fn the_page_makes_room_for_the_editor_only_while_it_is_on_screen() {
    let (mut browser, tab) = editing();
    let width = |browser: &Browser, tab| browser.engine().page(tab).unwrap().size.width;
    let beside = width(&browser, tab);
    let other = browser.open("https://other.test/");
    assert!(browser.state().tweak_editor(browser.window()).is_none());
    assert!(width(&browser, other) > beside + 200.0);
    browser.activate(tab);
    assert!(browser.state().tweak_editor(browser.window()).is_some());
    assert!((width(&browser, tab) - beside).abs() < f32::EPSILON);
}

#[test]
fn closing_the_tab_closes_its_editor() {
    let (mut browser, tab) = editing();
    browser.report(EngineEvent::Closed { tab });
    assert_eq!(browser.window().tweak_editor, None);
}

// --- Scripts ----------------------------------------------------------------------------------------

#[test]
fn a_script_runs_when_it_is_finished_not_at_each_letter() {
    let (mut browser, _) = editing();
    browser.send(TweakCommand::WriteScript("document.title = 'a'".into()));
    assert_eq!(injected_scripts(&browser), "");
    assert_eq!(
        editor(&browser).script.as_deref(),
        Some("document.title = 'a'")
    );
    browser.send(TweakCommand::RunScript);
    assert!(injected_scripts(&browser).contains("document.title = 'a'"));
    assert_eq!(editor(&browser).script, None);
}

#[test]
fn a_script_being_written_is_not_lost_when_the_editor_closes() {
    let (mut browser, _) = editing();
    browser.send(TweakCommand::WriteScript("run()".into()));
    browser.send(TweakCommand::Close);
    assert_eq!(browser.documents().tweaks[0].script, "run()");
}

#[test]
fn the_tweaks_of_a_tab_go_from_the_widest_to_the_closest() {
    let mut browser = with_tweaks(vec![
        hiding(11, "docs.example.com", ".toc"),
        hiding(12, "example.com", ".ad"),
        hiding(13, "example.org", ".ad"),
    ]);
    let tab = browser.open("https://docs.example.com/");
    let found: Vec<TweakId> = browser
        .state()
        .tweaks_of(tab)
        .iter()
        .map(|t| t.id)
        .collect();
    assert_eq!(found, [TweakId(12), TweakId(11)]);
}
