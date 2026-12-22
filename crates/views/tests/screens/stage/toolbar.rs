//! The bar above the card.

use super::situations::{in_french, on_page, on_stage, on_window, reading, window_of};
use crate::support::{Screen, screen};
use solstice_application::features::browsing::PageCommand;
use solstice_application::features::command_bar::CommandBarCommand;
use solstice_application::features::permissions::SiteCommand;
use solstice_application::features::preview::PreviewCommand;
use solstice_application::features::settings::SettingsCommand;
use solstice_application::features::windows::WindowCommand;
use solstice_application::internal_page::SettingsSection;
use solstice_application::ports::engine::EngineEvent;
use solstice_application::state::WindowKind;
use solstice_application::{Command, State};
use solstice_domain::ids::{IdSequence, TabId, WindowId};
use solstice_domain::omnibox::CommandBarMode;
use solstice_domain::settings::SidebarSide;
use solstice_domain::shortcuts::Platform;
use solstice_domain::workspace::NewSpace;
use solstice_testkit::browser::Browser;
use solstice_ui::prelude::Role;
use solstice_ui::testing::{button, key, role};

fn with_toolbar() -> (Browser, TabId) {
    let (mut browser, tab) = reading();
    browser.arrange(|state| state.settings.show_toolbar = true);
    (browser, tab)
}

/// The page of a link that was sent to a window of its own.
fn mini_window() -> (Browser, TabId) {
    let (mut browser, tab) = reading();
    on_window(&mut browser, |window| {
        window.kind = WindowKind::Mini;
        window.mini_tab = Some(tab);
    });
    (browser, tab)
}

fn last(screen: &Screen) -> Option<&Command> {
    screen.messages().last()
}

#[test]
fn the_toolbar_is_there_only_when_asked_for() {
    assert!(!screen(reading().0).exists(on_stage(role(Role::Toolbar))));
    assert!(screen(with_toolbar().0).exists(on_stage(role(Role::Toolbar))));
}

#[test]
fn going_back_and_forward_needs_somewhere_to_go() {
    let (mut browser, tab) = with_toolbar();
    on_page(&mut browser, tab, |page| page.can_go_back = true);
    let mut screen = screen(browser);
    assert!(screen.find(on_stage(button("Forward"))).disabled);
    screen.click(on_stage(button("Back")));
    assert_eq!(last(&screen), Some(&Command::Page(tab, PageCommand::Back)));
}

#[test]
fn the_reload_button_stops_a_page_that_loads() {
    let (browser, tab) = with_toolbar();
    let mut screen = screen(browser);
    screen.click(on_stage(button("Reload")));
    let reload = PageCommand::Reload {
        ignore_cache: false,
    };
    assert_eq!(last(&screen), Some(&Command::Page(tab, reload)));
    screen.set(|browser| on_page(browser, tab, |page| page.loading = true));
    assert!(!screen.exists(on_stage(button("Reload"))));
    screen.click(on_stage(button("Stop loading")));
    assert_eq!(last(&screen), Some(&Command::Page(tab, PageCommand::Stop)));
}

#[test]
fn the_address_opens_the_command_bar_to_edit_it() {
    let (browser, _) = with_toolbar();
    let mut screen = screen(browser);
    let address = screen.find(button("Edit address"));
    assert_eq!(address.value.as_deref(), Some("example.com/stories/lisbon"));
    screen.click(button("Edit address"));
    let edit = CommandBarCommand::Open(CommandBarMode::EditAddress);
    assert_eq!(last(&screen), Some(&edit.into()));
}

#[test]
fn the_head_of_the_address_tells_about_the_site() {
    let mut screen = screen(with_toolbar().0);
    screen.click(button("About this site"));
    assert_eq!(last(&screen), Some(&SiteCommand::TogglePanel.into()));
}

#[test]
fn the_end_of_the_address_tells_the_zoom_and_ends_it() {
    let (mut browser, tab) = with_toolbar();
    browser.report(EngineEvent::ZoomChanged { tab, factor: 0.5 });
    browser.arrange(in_french);
    let mut screen = screen(browser);
    let zoomed = "Page affichée à 50\u{a0}%. Revenir à la taille réelle";
    screen.click(on_stage(button(zoomed)));
    let reset = Command::Page(tab, PageCommand::ResetZoom);
    assert_eq!(last(&screen), Some(&reset));
}

#[test]
fn without_a_tab_the_toolbar_offers_to_search() {
    let mut browser = Browser::new();
    browser.arrange(|state| state.settings.show_toolbar = true);
    let bar = role(Role::Toolbar);
    let mut screen = screen(browser);
    assert!(screen.find(button("Reload").within(&bar)).disabled);
    screen.click(button("Search or enter an address").within(&bar));
    let open = CommandBarCommand::Open(CommandBarMode::NewTab);
    assert_eq!(last(&screen), Some(&open.into()));
}

#[test]
fn a_page_of_the_browser_has_no_site_to_tell_about() {
    let (mut browser, _) = with_toolbar();
    browser.send(SettingsCommand::Open(SettingsSection::General));
    let screen = screen(browser);
    assert!(screen.exists(on_stage(button("Edit address"))));
    assert!(!screen.exists(on_stage(button("About this site"))));
}

#[test]
fn a_mini_window_sends_its_page_to_its_space() {
    let (browser, _) = mini_window();
    let space = browser.window().space;
    let name = browser.state().workspace.space(space).unwrap().name.clone();
    let mut screen = screen(browser);
    screen.click(button(format!("Keep in {name}")));
    assert_eq!(
        last(&screen),
        Some(&PreviewCommand::SendToSpace(space).into())
    );
    assert!(
        !screen.exists(button("Choose another space")),
        "there is no other"
    );
}

#[test]
fn a_mini_window_can_choose_another_space() {
    let (mut browser, _) = mini_window();
    let mut other = None;
    browser.arrange(|state| {
        let garden = NewSpace {
            name: "Garden".into(),
            icon: state.workspace.spaces()[0].icon.clone(),
            theme: state.workspace.spaces()[0].theme.clone(),
            profile: state.workspace.spaces()[0].profile,
        };
        let mut ids = IdSequence::default();
        ids.skip_past(20_000);
        other = Some(state.workspace.create_space(&mut ids, garden).unwrap());
    });
    let mut screen = screen(browser);
    screen.click(button("Choose another space"));
    screen.settle();
    screen.click(role(Role::MenuItem).named("Garden"));
    let send = PreviewCommand::SendToSpace(other.unwrap());
    assert_eq!(last(&screen), Some(&send.into()));
}

#[test]
fn a_mini_window_moves_by_its_toolbar() {
    let (browser, _) = mini_window();
    let id = browser.window_id();
    let mut screen = window_of(browser, id);
    let bar = screen.bounds(role(Role::Toolbar));
    let address = screen.bounds(button("Edit address"));
    let empty = address.x + address.width + 20.0;
    screen.move_pointer(empty, bar.y + bar.height / 2.0);
    screen.press_button(solstice_ui::PointerButton::Primary);
    assert_eq!(last(&screen), Some(&WindowCommand::StartMoving.into()));
}

#[test]
fn the_buttons_of_a_mini_window_cover_nothing_of_its_toolbar() {
    let (browser, _) = mini_window();
    let screen = screen(browser);
    let own = screen.bounds(key("window-controls"));
    let bar = screen.bounds(role(Role::Toolbar));
    assert!(own.x > bar.x && own.x + own.width <= bar.x + bar.width);
    for control in screen.find_all(role(Role::Button).within(role(Role::Toolbar))) {
        let end = control.bounds.x + control.bounds.width;
        assert!(end <= own.x, "{} is covered", control.name);
    }
}

#[test]
fn on_a_mac_the_buttons_of_the_system_have_their_room() {
    let (mut browser, _) = mini_window();
    browser.arrange(|state| state.environment.platform = Platform::MacOs);
    let screen = screen(browser);
    let start = screen.bounds(role(Role::Toolbar)).x;
    assert!(screen.bounds(button("Back")).x - start > 60.0);
}

/// How far the first button is from the start of the toolbar of a Mac.
fn room_on_a_mac(arrange: impl FnOnce(&mut State, WindowId)) -> f32 {
    let (mut browser, _) = with_toolbar();
    let window = browser.window_id();
    browser.arrange(|state| {
        state.environment.platform = Platform::MacOs;
        arrange(state, window);
    });
    let screen = screen(browser);
    let start = screen.bounds(role(Role::Toolbar)).x;
    screen.bounds(on_stage(button("Back"))).x - start
}

#[test]
fn on_a_mac_the_toolbar_makes_room_only_when_the_buttons_of_the_system_are_over_it() {
    let docked = |state: &mut State, _| state.settings.sidebar_side = SidebarSide::Left;
    assert!(room_on_a_mac(docked) < 20.0);
    let opposite = |state: &mut State, _| state.settings.sidebar_side = SidebarSide::Right;
    assert!(room_on_a_mac(opposite) > 60.0);
    let alone = |state: &mut State, id| {
        state.windows.get_mut(&id).unwrap().sidebar.docked = false;
    };
    assert!(room_on_a_mac(alone) > 60.0);
    let everywhere = |state: &mut State, id| {
        let window = state.windows.get_mut(&id).unwrap();
        window.sidebar.docked = false;
        window.fullscreen = true;
    };
    assert!(room_on_a_mac(everywhere) < 20.0);
}

#[test]
fn the_tooltip_of_a_button_teaches_its_keys() {
    let mut screen = screen(with_toolbar().0);
    screen.hover(on_stage(button("Reload")));
    screen.advance(1_000.0);
    let words = screen.tooltip().unwrap();
    assert!(
        words.starts_with("Reload") && words.contains("Ctrl"),
        "{words}"
    );
}
