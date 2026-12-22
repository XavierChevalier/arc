//! The first row and the address pill.

use super::furnished::{Known, known, wake};
use crate::support::screen;
use solstice_application::Command;
use solstice_application::features::browsing::PageCommand;
use solstice_application::features::command_bar::CommandBarCommand;
use solstice_application::features::permissions::SiteCommand;
use solstice_application::features::sidebar::SidebarCommand;
use solstice_application::features::tabs::TabCommand;
use solstice_application::features::tweaks::TweakCommand;
use solstice_application::ports::engine::EngineEvent;
use solstice_domain::omnibox::CommandBarMode;
use solstice_domain::page::ConnectionSecurity;
use solstice_testkit::browser::Browser;
use solstice_ui::prelude::Role;
use solstice_ui::testing::{Query, button, role};

fn pill() -> Query {
    role(Role::Button).containing("Address")
}

#[test]
fn back_and_forward_are_off_until_the_page_has_somewhere_to_go() {
    let Known {
        mut browser, talk, ..
    } = known();
    wake(&mut browser, &[talk], |page| page.can_go_back = true);
    let mut screen = screen(browser);
    assert!(screen.find(button("Forward")).disabled);
    screen.click(button("Back"));
    assert_eq!(screen.messages(), [Command::Page(talk, PageCommand::Back)]);
}

#[test]
fn reload_becomes_stop_while_the_page_arrives() {
    let Known {
        mut browser, talk, ..
    } = known();
    wake(&mut browser, &[talk], |page| page.loading = true);
    let mut screen = screen(browser);
    assert!(!screen.exists(button("Reload")));
    screen.click(button("Stop loading"));
    assert_eq!(screen.messages(), [Command::Page(talk, PageCommand::Stop)]);
    screen.set(|browser| wake(browser, &[talk], |page| page.loading = false));
    screen.take_messages();
    screen.click(button("Reload"));
    let ignore_cache = false;
    assert_eq!(
        screen.messages(),
        [Command::Page(talk, PageCommand::Reload { ignore_cache })]
    );
}

#[test]
fn the_sidebar_can_be_put_away_with_its_own_button() {
    let mut screen = screen(known().browser);
    screen.click(button("Hide the sidebar"));
    assert_eq!(screen.messages(), [SidebarCommand::Toggle.into()]);
}

#[test]
fn the_pill_names_the_site_and_opens_the_command_bar_on_the_address() {
    let mut screen = screen(known().browser);
    let pill = pill();
    assert_eq!(screen.find(&pill).name, "Address: talks.example.com");
    screen.click(&pill);
    let mode = CommandBarMode::EditAddress;
    assert_eq!(screen.messages(), [CommandBarCommand::Open(mode).into()]);
}

#[test]
fn without_a_tab_the_pill_invites_to_open_one() {
    let mut screen = screen(Browser::new());
    screen.click(button("Search or go to a site"));
    let mode = CommandBarMode::NewTab;
    assert_eq!(screen.messages(), [CommandBarCommand::Open(mode).into()]);
}

#[test]
fn a_page_on_its_way_is_not_called_insecure_before_the_site_answers() {
    let Known {
        mut browser, talk, ..
    } = known();
    wake(&mut browser, &[talk], |page| {
        page.loading = true;
        page.security = ConnectionSecurity::Insecure;
    });
    let screen = screen(browser);
    assert!(!screen.exists(role(Role::Button).containing("Not secure")));
    assert!(screen.exists(role(Role::Button).containing("Secure connection")));
}

#[test]
fn the_state_of_the_connection_leads_to_what_is_known_about_the_site() {
    let states = [
        (ConnectionSecurity::Secure, "Secure connection"),
        (ConnectionSecurity::Insecure, "Not secure"),
        (ConnectionSecurity::Broken, "cannot be checked"),
        (
            ConnectionSecurity::Local,
            "On your computer or your network",
        ),
    ];
    for (security, words) in states {
        let Known {
            mut browser, talk, ..
        } = known();
        browser.arrange(|state| {
            state.pages.get_mut(&talk).unwrap().page.security = security;
        });
        let mut screen = screen(browser);
        // The pill around it must not take the click for itself.
        screen.click(role(Role::Button).containing(words));
        assert_eq!(screen.messages(), [SiteCommand::TogglePanel.into()]);
    }
}

#[test]
fn a_site_that_is_zoomed_says_so_and_goes_back_to_its_size() {
    let Known {
        mut browser, talk, ..
    } = known();
    wake(&mut browser, &[talk], |_| {});
    let zoomed = button("Shown at 125%. Return to actual size").within(pill());
    let mut screen = screen(browser);
    assert!(!screen.exists(&zoomed));
    screen.set(|browser| {
        let (tab, factor) = (talk, 1.25);
        browser.report(EngineEvent::ZoomChanged { tab, factor });
    });
    screen.settle();
    // The pill around it must not take the click for itself.
    screen.click(&zoomed);
    assert_eq!(
        screen.messages(),
        [Command::Page(talk, PageCommand::ResetZoom)]
    );
}

#[test]
fn a_page_that_could_not_be_shown_has_no_size() {
    let Known {
        mut browser, talk, ..
    } = known();
    wake(&mut browser, &[talk], |_| {});
    let (tab, factor) = (talk, 1.25);
    browser.report(EngineEvent::ZoomChanged { tab, factor });
    wake(&mut browser, &[talk], |page| page.crashed = true);
    let screen = screen(browser);
    assert!(!screen.exists(button("Shown at 125%. Return to actual size")));
}

#[test]
fn copying_and_tweaking_show_up_when_the_pointer_comes() {
    let known = known();
    let mut screen = screen(known.browser);
    let copy = button("Copy address").within(pill());
    // Out of the way until then: the name of the site takes the whole pill.
    assert!(screen.bounds(&copy).width < 0.5);
    screen.hover(pill());
    screen.settle();
    screen.click(&copy);
    screen.click(button("Tweak this site"));
    assert_eq!(
        screen.messages(),
        [
            TabCommand::CopyAddress(known.talk).into(),
            TweakCommand::Edit(known.talk).into()
        ]
    );
}
