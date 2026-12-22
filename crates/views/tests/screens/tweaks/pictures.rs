//! The editor compared with reference pictures.

use super::import::{SCRIPT, receiving};
use super::{editing, news};
use crate::library::{at_night, in_french};
use crate::support::{crop, picture};
use solstice_application::features::tweaks::{TweakCommand, TweakPanel};
use solstice_domain::theme::brand;
use solstice_domain::tweaks::{FontChoice, Tweak};
use solstice_testkit::browser::{Browser, WINDOW};
use solstice_testkit::golden::assert_golden;

fn dusk() -> Tweak {
    Tweak {
        tint: Some(brand::DUSK),
        saturation: -0.35,
        contrast: 0.1,
        invert: true,
        font: FontChoice::Serif,
        font_scale: 1.15,
        hidden: vec![
            "#banner".into(),
            "main > div.sidebar:nth-of-type(3) > section.related-articles".into(),
        ],
        css: "article {\n  max-width: 40rem;\n}".into(),
        ..news()
    }
}

/// The editor alone.
fn editor(browser: Browser) -> image::RgbaImage {
    let area = browser.state().layout(browser.window()).side_panel.unwrap();
    crop(&picture(browser, 1.0), area, 1.0)
}

fn showing(tweak: Tweak, panel: TweakPanel) -> Browser {
    let (mut browser, _) = editing(tweak);
    browser.send(TweakCommand::ShowPanel(panel));
    browser
}

#[test]
fn the_look_of_a_site() {
    let browser = showing(dusk(), TweakPanel::Look);
    assert_golden("screens/tweaks-look", &editor(browser));
}

#[test]
fn a_tweak_that_is_off_at_night_in_french() {
    let off = Tweak {
        enabled: false,
        name: "Les actualités du soir, sans rien qui clignote".into(),
        ..dusk()
    };
    let mut browser = showing(off, TweakPanel::Look);
    in_french(&mut browser);
    at_night(&mut browser);
    assert_golden("screens/tweaks-look-night", &editor(browser));
}

#[test]
fn hidden_elements_while_pointing_at_others() {
    let mut browser = showing(dusk(), TweakPanel::Hidden);
    browser.send(TweakCommand::StartPicking);
    assert_golden("screens/tweaks-picking", &editor(browser));
}

#[test]
fn nothing_hidden_yet() {
    let mut browser = showing(news(), TweakPanel::Hidden);
    in_french(&mut browser);
    assert_golden("screens/tweaks-nothing-hidden", &editor(browser));
}

#[test]
fn a_script_being_written() {
    let mut browser = showing(dusk(), TweakPanel::Code);
    browser.send(TweakCommand::WriteScript(SCRIPT.into()));
    assert_golden("screens/tweaks-code", &editor(browser));
}

#[test]
fn a_tweak_with_a_script_received_from_someone() {
    let browser = receiving(Some(SCRIPT));
    let mut middle = browser.state().layout(browser.window()).card;
    middle.x = 380.0;
    middle.width = WINDOW.width - 760.0;
    let picture = crop(&picture(browser, 1.0), middle, 1.0);
    assert_golden("screens/tweaks-import", &picture);
}
