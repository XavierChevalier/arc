//! Tweaks received from someone.

use super::{HOST, NEWS, news, with_tweaks};
use crate::support::{Screen, screen};
use solstice_application::features::tweaks::TweakImport;
use solstice_domain::theme::brand;
use solstice_domain::tweaks::{ImportedTweak, Tweak};
use solstice_testkit::browser::Browser;
use solstice_ui::testing::{Query, button, label, role};
use solstice_ui::{Key, Role};

pub(super) const SCRIPT: &str = "document.title = 'Calm';";

/// A tweak was read from the clipboard. Its script is kept apart.
pub(super) fn receiving(script: Option<&str>) -> Browser {
    let mut browser = with_tweaks(Vec::new());
    browser.open("https://news.example.com/today");
    let window = browser.window_id();
    browser.arrange(|state| {
        state.tweak_import = Some(TweakImport {
            window,
            tweaks: vec![ImportedTweak {
                tweak: Tweak {
                    tint: Some(brand::DUSK),
                    ..news()
                },
                withheld_script: script.map(String::from),
                loads_remote_files: script.is_some(),
            }],
        });
    });
    browser
}

fn question() -> Query {
    role(Role::Dialog).named("Add this tweak?")
}

fn scripts(screen: &Screen) -> Vec<String> {
    let tweaks = screen.state().state().tweaks.iter();
    tweaks.map(|tweak| tweak.script.clone()).collect()
}

#[test]
fn a_tweak_is_shown_before_it_is_added() {
    let mut screen = screen(receiving(None));
    assert!(screen.exists(label("Quiet evening").within(question())));
    assert!(screen.exists(label(HOST).within(question())));
    assert!(screen.state().state().tweaks.is_empty());
    screen.press_key(Key::Enter);
    assert_eq!(scripts(&screen), [""]);
}

#[test]
fn a_script_is_read_before_it_can_run() {
    let mut screen = screen(receiving(Some(SCRIPT)));
    let source = role(Role::Code).named("Script").within(question());
    assert!(screen.exists(label(SCRIPT).within(source)));
    screen.click(button("Add and run the script").within(question()));
    assert_eq!(scripts(&screen), [SCRIPT]);
}

#[test]
fn enter_never_accepts_a_script() {
    let mut screen = screen(receiving(Some(SCRIPT)));
    screen.press_key(Key::Enter);
    assert_eq!(scripts(&screen), [""]);
}

#[test]
fn escape_refuses_everything() {
    let mut screen = screen(receiving(Some(SCRIPT)));
    screen.press_key(Key::Escape);
    assert!(screen.state().state().tweaks.is_empty());
    assert!(screen.state().state().tweak_import.is_none());
    assert!(screen.state().state().tweak(NEWS).is_none());
}
