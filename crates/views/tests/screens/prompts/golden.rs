//! Reference pictures of the questions of pages.

use super::{asking_in_a_narrow_pane, certificate, dangerous_file, permission, save_password};
use crate::stage::situations::{
    around, ask, in_french, in_the_dark, open, pictured, reading, whole_card,
};
use crate::support::Screen;
use image::RgbaImage;
use solstice_application::features::prompts::PageQuestion;
use solstice_application::ports::engine::DialogKind;
use solstice_application::state::State;
use solstice_domain::permissions::PermissionKind;
use solstice_testkit::golden::assert_golden;
use solstice_ui::prelude::Role;
use solstice_ui::testing::{button, role};

fn nothing(_: &mut Screen) {}

fn question(question: PageQuestion, manner: impl FnOnce(&mut State)) -> RgbaImage {
    let (mut browser, tab) = reading();
    browser.arrange(manner);
    ask(&mut browser, tab, question);
    pictured(browser, around(role(Role::AlertDialog)), nothing)
}

#[test]
fn a_site_wants_the_camera_and_the_microphone() {
    let wishes = vec![PermissionKind::Camera, PermissionKind::Microphone];
    let asked = question(permission(wishes), |_| {});
    assert_golden("screens/prompts-permission", &asked);
}

#[test]
fn the_same_in_a_narrow_pane() {
    let wishes = vec![PermissionKind::Camera, PermissionKind::WindowManagement];
    let mut browser = asking_in_a_narrow_pane(permission(wishes));
    browser.arrange(in_french);
    let asked = pictured(browser, around(role(Role::AlertDialog)), nothing);
    assert_golden("screens/prompts-narrow", &asked);
}

#[test]
fn a_password_to_save_at_night() {
    let asked = question(save_password("ada@example.com", false), |state| {
        in_the_dark(state);
        in_french(state);
    });
    assert_golden("screens/prompts-password-night", &asked);
}

#[test]
fn a_file_with_a_long_name_that_can_do_harm() {
    let name = "holiday photos from the summer of twenty twenty five in Lisbon.jpg.exe";
    let asked = question(dangerous_file(name), in_french);
    assert_golden("screens/prompts-dangerous-file", &asked);
}

#[test]
fn a_page_that_has_something_to_ask() {
    let message = "What is your name?\n\n\n\nWe will only use it to greet you, and to write a \
                   sentence that is long enough to need a second line.";
    let asked = PageQuestion::Dialog {
        request: super::REQUEST,
        kind: DialogKind::Prompt,
        origin: "https://example.com".into(),
        message: message.into(),
        default_text: "Ada".into(),
    };
    assert_golden("screens/prompts-dialog", &question(asked, |_| {}));
}

#[test]
fn a_server_wants_to_know_who_comes_at_night() {
    let (mut browser, _) = reading();
    browser.arrange(in_the_dark);
    let url = "http://router.example.com/";
    let tab = open(&mut browser, url, "Router");
    let realm = "Solstice needs your password";
    let sign_in = super::fields::sign_in_to(url, false, realm, false);
    ask(&mut browser, tab, sign_in);
    let asked = pictured(browser, around(role(Role::AlertDialog)), nothing);
    assert_golden("screens/prompts-sign-in-night", &asked);
}

#[test]
fn a_certificate_with_its_details() {
    let (mut browser, tab) = reading();
    ask(&mut browser, tab, certificate::expired());
    let asked = pictured(browser, whole_card, |screen| {
        screen.click(button("Details"));
    });
    assert_golden("screens/prompts-certificate", &asked);
}
