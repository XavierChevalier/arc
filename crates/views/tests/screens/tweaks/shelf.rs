//! The tweaks of the library.

use super::{NEWS, news, with_tweaks};
use crate::library::{card, visit};
use crate::support::screen;
use solstice_application::features::tweaks::TweakCommand;
use solstice_domain::ids::TweakId;
use solstice_domain::theme::brand;
use solstice_domain::tweaks::Tweak;
use solstice_testkit::browser::Browser;
use solstice_testkit::golden::assert_golden;
use solstice_ui::Role;
use solstice_ui::testing::{button, label, role};

fn library(tweaks: Vec<Tweak>) -> Browser {
    let mut browser = with_tweaks(tweaks);
    visit(&mut browser, "solstice://library/tweaks");
    browser
}

fn shelf() -> Browser {
    let docs = Tweak {
        enabled: false,
        script: "tidy()".into(),
        font_scale: 1.2,
        ..Tweak::new(TweakId(32), "docs.example.org")
    };
    let evening = Tweak {
        tint: Some(brand::DUSK),
        hidden: vec!["#banner".into(), ".ads".into()],
        ..news()
    };
    let long = "A very long name for a tweak that only hides one small thing on this site";
    let mail = Tweak {
        name: long.into(),
        hidden: vec!["#offer".into()],
        ..Tweak::new(TweakId(33), "mail.example.net")
    };
    library(vec![docs, evening, mail])
}

#[test]
fn a_tweak_is_turned_off_from_the_library() {
    let mut screen = screen(shelf());
    screen.click(role(Role::Switch).named("Apply Quiet evening"));
    assert!(!screen.state().state().tweak(NEWS).unwrap().enabled);
}

#[test]
fn a_tweak_opens_on_its_site() {
    let mut screen = screen(shelf());
    screen.click(button("Edit Quiet evening"));
    let window = screen.state().window();
    assert_eq!(window.tweak_editor.as_ref().unwrap().tweak, NEWS);
    let tab = screen.state().active_tab().unwrap();
    let address = screen.state().state().address(tab);
    assert_eq!(address, Some("https://news.example.com/"));
}

#[test]
fn a_tweak_says_what_it_does() {
    let screen = screen(shelf());
    let details = |name| screen.find(button(name)).description;
    assert_eq!(
        details("Edit Quiet evening").as_deref(),
        Some("news.example.com · colours, 2 hidden elements")
    );
    // The site is not told twice.
    assert_eq!(
        details("Edit docs.example.org").as_deref(),
        Some("text, script")
    );
}

#[test]
fn a_tweak_is_copied_from_the_library() {
    let mut screen = screen(shelf());
    let item = role(Role::ListItem).containing("Quiet evening");
    screen.click(button("Copy to share").within(item));
    let export = TweakCommand::Export(NEWS);
    assert!(screen.messages().contains(&export.into()));
}

#[test]
fn a_tweak_from_someone_is_pasted_in_the_library() {
    let mut screen = screen(library(Vec::new()));
    assert!(screen.exists(label("No tweaks yet")));
    screen.click(button("Paste a tweak"));
    assert!(screen.messages().contains(&TweakCommand::Import.into()));
}

#[test]
fn every_tweak_in_a_list() {
    assert_golden("screens/tweaks-library", &card(shelf(), 1.0));
}
