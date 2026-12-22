//! Restyling a site beside its page.

#![allow(
    clippy::unwrap_used,
    reason = "a test that goes wrong should stop at once"
)]

mod import;
mod pictures;
mod shelf;

use crate::support::{Screen, screen};
use solstice_application::Documents;
use solstice_application::features::tweaks::{TweakCommand, TweakPanel};
use solstice_application::ports::engine::EngineEvent;
use solstice_domain::ids::{TabId, TweakId};
use solstice_domain::theme::brand;
use solstice_domain::tweaks::{FontChoice, TextCase, Tweak};
use solstice_testkit::browser::Browser;
use solstice_ui::testing::{Query, button, label, role};
use solstice_ui::{Key, Modifiers, Role};

const NEWS: TweakId = TweakId(31);
const HOST: &str = "news.example.com";

fn news() -> Tweak {
    Tweak {
        name: "Quiet evening".into(),
        ..Tweak::new(NEWS, HOST)
    }
}

fn with_tweaks(tweaks: Vec<Tweak>) -> Browser {
    Browser::with_documents(Documents {
        tweaks,
        ..Documents::default()
    })
}

/// The editor of a tweak, beside the page of its site.
fn editing(tweak: Tweak) -> (Browser, TabId) {
    let mut browser = with_tweaks(vec![tweak]);
    let tab = browser.open("https://news.example.com/today");
    browser.send(TweakCommand::Edit(tab));
    (browser, tab)
}

fn editor(tweak: Tweak) -> Screen {
    screen(editing(tweak).0)
}

fn tweak(screen: &Screen) -> Tweak {
    screen.state().state().tweak(NEWS).unwrap().clone()
}

fn in_editor(query: Query) -> Query {
    query.within(role(Role::Complementary).named("Tweak this site"))
}

fn show(screen: &mut Screen, part: &str) {
    let parts = role(Role::RadioGroup).named("What to change");
    screen.click(role(Role::RadioButton).named(part).within(parts));
}

#[test]
fn a_tint_dyes_the_page_at_once() {
    let mut screen = editor(news());
    screen.click(in_editor(role(Role::RadioButton).named("Tide")));
    assert_eq!(tweak(&screen).tint, Some(brand::TIDE));
    screen.click(in_editor(role(Role::RadioButton).named("No tint")));
    assert_eq!(tweak(&screen).tint, None);
}

#[test]
fn any_hue_can_be_chosen_once_there_is_a_tint() {
    let mut screen = editor(news());
    let hue = || in_editor(role(Role::Slider).named("Hue"));
    assert!(!screen.exists(hue()));
    screen.click(in_editor(role(Role::RadioButton).named("Tide")));
    screen.settle();
    screen.click(hue());
    let tint = tweak(&screen).tint;
    assert!(tint.is_some() && tint != Some(brand::TIDE));
}

#[test]
fn sliders_answer_to_the_arrows() {
    let mut screen = editor(news());
    // The keyboard is in the page until something of the editor takes it.
    screen.click(in_editor(role(Role::TextInput)));
    for (name, value) in [
        ("Saturation", (|t| t.saturation) as fn(&Tweak) -> f32),
        ("Brightness", |t| t.brightness),
        ("Contrast", |t| t.contrast),
        ("Size", |t| t.font_scale - 1.0),
    ] {
        reach(&mut screen, &in_editor(role(Role::Slider).named(name)));
        screen.press_key(Key::ArrowRight);
        screen.press_key(Key::ArrowRight);
        let value = value(&tweak(&screen));
        assert!((value - 0.1).abs() < 0.001, "{name}: {value}");
    }
}

/// Goes to a control with the Tab key.
fn reach(screen: &mut Screen, query: &Query) {
    for _ in 0..40 {
        if screen.is_focused(query.clone()) {
            return;
        }
        screen.press_key(Key::Tab);
    }
    assert!(screen.is_focused(query.clone()), "out of reach");
}

#[test]
fn letters_change_of_font_and_of_case() {
    let mut screen = editor(news());
    choose(&mut screen, "Font", "Monospaced");
    choose(&mut screen, "Case", "lowercase");
    let tweak = tweak(&screen);
    assert_eq!(tweak.font, FontChoice::Mono);
    assert_eq!(tweak.text_case, TextCase::Lowercase);
}

fn choose(screen: &mut Screen, setting: &str, choice: &str) {
    screen.click(in_editor(role(Role::ComboBox).named(setting)));
    screen.settle();
    screen.click(role(Role::ListBoxOption).named(choice));
    screen.settle();
}

#[test]
fn a_dark_page_is_one_switch_away() {
    let mut screen = editor(news());
    screen.click(in_editor(role(Role::Switch).named("Invert colours")));
    assert!(tweak(&screen).invert);
}

#[test]
fn a_tweak_is_turned_off_without_losing_its_settings() {
    let mut screen = editor(Tweak {
        tint: Some(brand::ROSE),
        ..news()
    });
    screen.click(in_editor(role(Role::Switch).named("Apply this tweak")));
    assert!(!tweak(&screen).enabled);
    assert_eq!(tweak(&screen).tint, Some(brand::ROSE));
}

#[test]
fn a_tweak_is_renamed_where_its_name_is() {
    let mut screen = editor(news());
    screen.click(in_editor(role(Role::TextInput).named("Name of the tweak")));
    screen.press_key((Modifiers::CONTROL, 'a'.into()));
    screen.type_text("Calm");
    assert_eq!(tweak(&screen).name, "Calm");
}

#[test]
fn only_a_tweak_that_changes_something_can_be_reset() {
    let reset = || in_editor(button("Start over"));
    assert!(editor(news()).find(reset()).disabled);
    let mut screen = editor(Tweak {
        contrast: 0.4,
        ..news()
    });
    screen.click(reset());
    assert_eq!(tweak(&screen), news());
}

#[test]
fn a_tweak_is_deleted_after_a_question() {
    let mut screen = editor(news());
    screen.click(in_editor(button("Delete")));
    assert!(screen.state().state().tweak(NEWS).is_some());
    let question = role(Role::Dialog).named("Delete this tweak?");
    screen.click(button("Delete").within(question));
    assert!(screen.state().state().tweak(NEWS).is_none());
}

#[test]
fn the_other_tweaks_of_the_site_are_in_a_menu() {
    let quiet = Tweak {
        name: "Fewer colours".into(),
        saturation: -0.5,
        ..Tweak::new(TweakId(32), HOST)
    };
    let mut browser = with_tweaks(vec![news(), quiet]);
    let tab = browser.open("https://news.example.com/today");
    browser.send(TweakCommand::Edit(tab));
    let mut screen = screen(browser);
    screen.click(in_editor(button("Tweaks for news.example.com")));
    screen.click(role(Role::MenuItemCheckBox).named("Quiet evening"));
    let edited = screen.state().window().tweak_editor.as_ref().unwrap().tweak;
    assert_eq!(edited, NEWS);
}

#[test]
fn elements_are_pointed_at_in_the_page() {
    let (mut browser, tab) = editing(news());
    browser.send(TweakCommand::ShowPanel(TweakPanel::Hidden));
    let mut screen = screen(browser);
    screen.click(button("Hide something"));
    assert!(screen.exists(label("Point at what bothers you")));
    screen.set(|browser| {
        let selector = Some(String::from("#banner"));
        browser.report(EngineEvent::ElementPicked { tab, selector });
    });
    assert_eq!(tweak(&screen).hidden, ["#banner"]);
    let picking = |screen: &Screen| {
        screen
            .state()
            .window()
            .tweak_editor
            .clone()
            .unwrap()
            .picking
    };
    assert!(picking(&screen), "several can be chosen in a row");
    screen.press_key(Key::Escape);
    assert!(!picking(&screen));
}

#[test]
fn a_hidden_element_comes_back() {
    let mut screen = editor(Tweak {
        hidden: vec!["#banner".into(), ".ads".into()],
        ..news()
    });
    show(&mut screen, "Hidden");
    let item = role(Role::ListItem).containing("#banner");
    screen.click(button("Show it again").within(item));
    assert_eq!(tweak(&screen).hidden, [".ads"]);
}

#[test]
fn a_style_sheet_applies_as_it_is_typed() {
    let mut screen = editor(news());
    show(&mut screen, "Code");
    screen.settle();
    screen.click(role(Role::MultilineTextInput).named("Style sheet"));
    screen.type_text("p {}");
    assert_eq!(tweak(&screen).css, "p {}");
}

#[test]
fn a_script_waits_until_it_is_run() {
    let mut screen = editor(news());
    show(&mut screen, "Code");
    screen.settle();
    let run = || in_editor(button("Run"));
    assert!(!screen.exists(run()));
    screen.click(role(Role::MultilineTextInput).named("Script"));
    screen.type_text("stop()");
    assert_eq!(tweak(&screen).script, "");
    screen.click(run());
    assert_eq!(tweak(&screen).script, "stop()");
}

#[test]
fn a_tweak_is_shared_and_closed_from_its_editor() {
    let mut screen = editor(news());
    screen.click(in_editor(button("Copy to share")));
    let export = TweakCommand::Export(NEWS);
    assert!(screen.messages().contains(&export.into()));
    screen.click(in_editor(button("Close the editor")));
    screen.settle();
    assert!(!screen.exists(role(Role::Complementary).named("Tweak this site")));
}
