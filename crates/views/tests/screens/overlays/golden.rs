//! Reference pictures of what floats above the stage.

use super::mini_player::watching;
use super::site_panel::answered;
use super::{confirm, switcher, toasts};
use crate::stage::situations::{
    around, in_french, in_the_dark, on_page, overlay, pictured, reading, whole_card,
};
use crate::support::Screen;
use solstice_application::features::permissions::SiteCommand;
use solstice_application::state::Question;
use solstice_domain::page::ConnectionSecurity;
use solstice_testkit::golden::assert_golden;
use solstice_ui::prelude::Role;
use solstice_ui::testing::{button, role};

fn nothing(_: &mut Screen) {}

#[test]
fn the_recent_tabs_at_night() {
    let (mut browser, _) = switcher::three_tabs();
    browser.arrange(in_the_dark);
    let board = pictured(browser, around(role(Role::ListBox)), nothing);
    assert_golden("screens/overlays-switcher-night", &board);
}

#[test]
fn a_film_in_the_corner_under_the_pointer() {
    let (browser, _) = watching(true);
    let player = role(Role::Group).containing("Mini player");
    let hovered = player.clone();
    let shown = pictured(browser, around(player), |screen| screen.hover(hovered));
    assert_golden("screens/overlays-mini-player", &shown);
}

#[test]
fn what_is_known_of_a_safe_site() {
    let mut browser = answered();
    let tab = browser.active_tab().unwrap();
    on_page(&mut browser, tab, |page| page.blocked_requests = 14);
    browser.send(SiteCommand::TogglePanel);
    let panel = pictured(browser, around(role(Role::Dialog)), nothing);
    assert_golden("screens/overlays-site", &panel);
}

#[test]
fn what_is_known_of_an_exposed_site_at_night() {
    let (mut browser, tab) = reading();
    browser.arrange(in_the_dark);
    browser.arrange(in_french);
    on_page(&mut browser, tab, |page| {
        page.security = ConnectionSecurity::Insecure;
    });
    browser.send(SiteCommand::TogglePanel);
    let panel = pictured(browser, around(role(Role::Dialog)), nothing);
    assert_golden("screens/overlays-site-exposed-night", &panel);
}

#[test]
fn are_you_sure() {
    let (mut browser, _) = reading();
    browser.arrange(in_french);
    let question = Question::DeleteProfile {
        name: "Famille".into(),
    };
    overlay(&mut browser, confirm::about(question));
    let shown = pictured(browser, around(role(Role::Dialog)), |screen| {
        screen.hover(button("Annuler"));
    });
    assert_golden("screens/overlays-confirm", &shown);
}

#[test]
fn several_things_have_just_happened() {
    let picture = pictured(toasts::three_messages(), whole_card, nothing);
    let height = picture.height();
    let foot = image::imageops::crop_imm(&picture, 0, height - 220, picture.width(), 220);
    assert_golden("screens/overlays-toasts", &foot.to_image());
}
