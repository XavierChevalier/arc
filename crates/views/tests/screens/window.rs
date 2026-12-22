//! What every window has, whatever is open in it: its sky, its buttons, its sidebar, its card.

mod pictures;

use crate::sidebar::furnished::{Home, known, with_sidebar};
use crate::support::{Screen, screen};
use solstice_application::Command;
use solstice_application::features::command_bar::CommandBarCommand;
use solstice_application::features::sidebar::SidebarCommand;
use solstice_application::features::spaces::SpaceCommand;
use solstice_application::features::windows::WindowCommand;
use solstice_application::ports::system::WindowPlacement;
use solstice_domain::geometry::Rect;
use solstice_domain::layout::{SIDEBAR_MAX_WIDTH, SIDEBAR_WIDTH};
use solstice_domain::settings::SidebarSide;
use solstice_domain::shortcuts::Platform;
use solstice_testkit::browser::{Browser, WINDOW};
use solstice_ui::prelude::{Key, Role};
use solstice_ui::testing::{Query, button, key, role};
use solstice_views::shows_system_buttons;

fn sidebar() -> Query {
    role(Role::Navigation).named("Sidebar")
}

fn edge() -> Query {
    role(Role::Splitter).within(sidebar())
}

fn on_the_right(mut browser: Browser) -> Browser {
    browser.arrange(|state| state.settings.sidebar_side = SidebarSide::Right);
    browser
}

fn hidden(browser: Browser) -> Browser {
    with_sidebar(browser, |sidebar| sidebar.docked = false)
}

#[test]
fn the_page_of_the_active_tab_fills_the_card() {
    let mut browser = Browser::new();
    let tab = browser.open("https://example.com/");
    let card = browser.state().layout(browser.window()).card;
    let screen = screen(browser);
    let surfaces = &screen.frame().surfaces;
    assert_eq!(surfaces.len(), 1);
    assert_eq!(surfaces[0].surface, tab.0);
    let rect = surfaces[0].rect;
    let shown = Rect::new(rect.x, rect.y, rect.width, rect.height);
    assert_eq!(shown, card);
}

#[test]
fn the_buttons_of_the_window_do_what_they_say() {
    let mut browser = Browser::new();
    // Another one stays when this one closes.
    browser.send(WindowCommand::New);
    browser.send(CommandBarCommand::Close);
    let mut screen = screen(browser);
    for name in ["Minimize", "Maximize", "Close the window"] {
        screen.click(button(name).within(sidebar()));
    }
    let expected = [
        WindowCommand::Minimize,
        WindowCommand::ToggleMaximized,
        WindowCommand::Close,
    ];
    assert_eq!(screen.messages(), expected.map(Command::from));
}

#[test]
fn a_maximized_window_offers_to_go_back() {
    let mut browser = Browser::new();
    let window = browser.window_id();
    browser.arrange(|state| {
        state.windows.get_mut(&window).unwrap().placement = Some(WindowPlacement {
            frame: Rect::new(40.0, 40.0, 900.0, 600.0),
            maximized: true,
            fullscreen: false,
        });
    });
    let screen = screen(browser);
    assert!(screen.exists(button("Restore")));
    assert!(!screen.exists(button("Maximize")));
}

#[test]
fn on_macos_the_system_draws_its_own_buttons_and_nothing_is_under_them() {
    let mut browser = Browser::new();
    browser.arrange(|state| state.environment.platform = Platform::MacOs);
    let mut screen = screen(browser);
    assert!(!screen.exists(button("Minimize")));
    let toggle = || button("Hide the sidebar");
    assert!(screen.bounds(toggle()).x > 70.0);
    // With the sidebar on the right, they are over the card.
    screen.set(|browser| *browser = on_the_right(std::mem::take(browser)));
    let start = screen.bounds(sidebar()).x;
    assert!(screen.bounds(toggle()).x < start + 10.0);
}

/// A window of a Mac, without a toolbar.
fn on_a_mac() -> Browser {
    let mut browser = Browser::new();
    browser.arrange(|state| {
        state.environment.platform = Platform::MacOs;
        state.settings.show_toolbar = false;
    });
    browser
}

fn shows_theirs(browser: &Browser) -> bool {
    shows_system_buttons(browser.state(), browser.window_id())
}

#[test]
fn the_buttons_of_macos_never_cover_the_page() {
    assert!(shows_theirs(&on_a_mac()));
    let mut browser = hidden(on_a_mac());
    assert!(!shows_theirs(&browser));
    browser = with_sidebar(browser, |sidebar| sidebar.peeking = true);
    assert!(shows_theirs(&browser));
    // In full screen they are in the bar that slides in from the top.
    let window = browser.window_id();
    let mut browser = hidden(on_a_mac());
    browser.arrange(|state| state.windows.get_mut(&window).unwrap().fullscreen = true);
    assert!(shows_theirs(&browser));
}

#[test]
fn on_a_mac_a_sidebar_on_the_right_has_buttons_when_the_system_shows_none() {
    let mut browser = on_the_right(on_a_mac());
    assert!(!shows_theirs(&browser));
    let mut there = screen(std::mem::take(&mut browser));
    assert!(there.exists(button("Close the window").within(sidebar())));
    // Theirs come back with something to lie on, and one set is enough.
    there.set(|browser| browser.arrange(|state| state.settings.show_toolbar = true));
    assert!(!there.exists(button("Close the window").within(sidebar())));
}

#[test]
fn a_window_on_the_whole_screen_has_no_buttons() {
    let mut browser = Browser::new();
    let window = browser.window_id();
    browser.arrange(|state| state.windows.get_mut(&window).unwrap().fullscreen = true);
    assert!(!screen(browser).exists(button("Minimize")));
}

#[test]
fn whatever_is_empty_moves_the_window() {
    let start = Command::from(WindowCommand::StartMoving);
    let mut screen = screen(Browser::new());
    let margin = (WINDOW.width - 3.0, WINDOW.height / 2.0);
    let sidebar = screen.bounds(sidebar());
    let under_the_rows = (sidebar.center()[0], sidebar.bottom() - 120.0);
    let next_to_the_buttons = (sidebar.x + 130.0, sidebar.y + 14.0);
    for (x, y) in [margin, under_the_rows, next_to_the_buttons] {
        screen.click_at(x, y);
        assert_eq!(
            screen.take_messages(),
            std::slice::from_ref(&start),
            "at {x}, {y}"
        );
        screen.advance(1000.0);
    }
}

#[test]
fn a_double_click_on_what_is_empty_fills_the_screen() {
    let mut screen = screen(Browser::new());
    let edge = (WINDOW.width - 3.0, WINDOW.height / 2.0);
    screen.click_at(edge.0, edge.1);
    screen.click_at(edge.0, edge.1);
    let maximize = WindowCommand::ToggleMaximized.into();
    assert!(
        screen.messages().contains(&maximize),
        "{:?}",
        screen.messages()
    );
}

#[test]
fn what_can_be_pressed_does_not_move_the_window() {
    let mut screen = screen(known().browser);
    let moves = Command::from(WindowCommand::StartMoving);
    screen.click(button("Reload"));
    screen.click(role(Role::TreeItem).named("News"));
    screen.click(role(Role::Tab));
    screen.click_at(WINDOW.width / 2.0, WINDOW.height / 2.0);
    assert!(
        !screen.messages().contains(&moves),
        "{:?}",
        screen.messages()
    );
}

#[test]
fn the_edge_makes_the_sidebar_wider_and_a_double_click_forgets_it() {
    let mut screen = screen(Browser::new());
    screen.drag_by(edge(), 40.0, 0.0);
    screen.settle();
    let width = screen.bounds(sidebar()).width;
    assert!((width - SIDEBAR_WIDTH - 40.0).abs() < 4.0, "{width}");
    screen.drag_by(edge(), 900.0, 0.0);
    screen.settle();
    assert!((screen.bounds(sidebar()).width - SIDEBAR_MAX_WIDTH).abs() < 0.5);
    screen.double_click(edge());
    screen.settle();
    assert!((screen.bounds(sidebar()).width - SIDEBAR_WIDTH).abs() < 0.5);
}

#[test]
fn the_edge_follows_the_pointer_on_either_side() {
    let mut screen = screen(on_the_right(Browser::new()));
    let before = screen.bounds(sidebar());
    assert!(before.x > WINDOW.width / 2.0);
    screen.drag_by(edge(), -40.0, 0.0);
    screen.settle();
    let after = screen.bounds(sidebar());
    assert!((after.width - before.width - 40.0).abs() < 4.0);
    assert!((after.right() - before.right()).abs() < 0.5);
}

#[test]
fn arrows_move_the_edge_when_it_has_the_keyboard() {
    let mut screen = screen(Browser::new());
    for _ in 0..40 {
        if screen.is_focused(edge()) {
            break;
        }
        screen.press_key(Key::Tab);
    }
    screen.press_key(Key::ArrowRight);
    screen.settle();
    assert!(screen.bounds(sidebar()).width > SIDEBAR_WIDTH + 8.0);
}

#[test]
fn the_sidebar_slides_away_and_the_card_takes_its_place() {
    let mut screen = screen(known().browser);
    screen.set(|browser| browser.send(SidebarCommand::Toggle));
    screen.advance(60.0);
    let between = screen.bounds(key("sidebar")).x;
    screen.settle();
    assert!(!screen.exists(sidebar()));
    assert!(between < 0.0 && between > -SIDEBAR_WIDTH, "{between}");
    let page = screen.frame().surfaces[0].rect;
    assert!(page.width > WINDOW.width - 30.0);
}

fn floats(screen: &Screen) -> bool {
    screen.exists(sidebar()) && !screen.state().window().sidebar.docked
}

#[test]
fn a_hidden_sidebar_comes_when_the_pointer_rests_at_the_edge_and_leaves_with_it() {
    let mut screen = screen(hidden(known().browser));
    assert!(!floats(&screen));
    let page = screen.frame().surfaces[0].rect;
    screen.move_pointer(1.0, 300.0);
    screen.advance(600.0);
    screen.settle();
    assert!(floats(&screen));
    // It floats: the page does not move.
    assert_eq!(screen.frame().surfaces[0].rect, page);
    screen.move_pointer(WINDOW.width / 2.0, 300.0);
    screen.advance(1000.0);
    screen.settle();
    assert!(!floats(&screen));
}

#[test]
fn a_floating_sidebar_can_be_kept() {
    let browser = with_sidebar(hidden(known().browser), |sidebar| sidebar.peeking = true);
    let mut screen = screen(browser);
    screen.click(button("Keep the sidebar open"));
    assert!(screen.messages().contains(&SidebarCommand::Toggle.into()));
    assert!(screen.state().window().sidebar.docked);
}

#[test]
fn the_sky_goes_smoothly_from_one_space_to_the_next() {
    let mut home = Home::new();
    let first = home.space();
    home.theme(first, "first-light");
    let night = home.add_space("Night", "moon", "moonless");
    let mut screen = screen(home.browser());
    let sky = |screen: &Screen| format!("{:?}", screen.scene().commands.first());
    let day = sky(&screen);
    screen.set(|browser| browser.send(SpaceCommand::Switch(night)));
    screen.advance(80.0);
    let dusk = sky(&screen);
    screen.settle();
    let dark = sky(&screen);
    assert!(day != dusk && dusk != dark && day != dark);
}

#[test]
fn a_mini_window_has_no_sidebar_and_one_way_out() {
    let mut browser = known().browser;
    browser.send(WindowCommand::NewMini);
    let mut screen = screen(browser);
    // It opens on the command bar, which is in front.
    screen.set(|browser| {
        let window = browser.window_id();
        browser.arrange(|state| state.windows.get_mut(&window).unwrap().overlay = None);
    });
    screen.settle();
    assert!(!screen.exists(sidebar()));
    // Neither none, nor a second set over the first.
    let close = role(Role::Button).containing("Close");
    assert_eq!(screen.find_all(&close).len(), 1);
    screen.click(&close);
    assert!(screen.messages().contains(&WindowCommand::Close.into()));
}
