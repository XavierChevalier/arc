//! Pages that float over a tab, and pages with a window of their own.

#![expect(
    clippy::expect_used,
    reason = "a test that goes wrong should stop at once"
)]

use solstice_application::Effect;
use solstice_application::features::command_bar::CommandBarCommand;
use solstice_application::features::preview::PreviewCommand;
use solstice_application::features::splits::SplitCommand;
use solstice_application::features::tabs::TabCommand;
use solstice_application::features::toasts::{Message, Problem};
use solstice_application::features::windows::WindowCommand;
use solstice_application::ports::engine::{ContextTarget, EngineEvent, EngineRequest};
use solstice_application::state::{Overlay, WindowKind};
use solstice_application::{Command, Event, event::WindowEvent};
use solstice_domain::ids::{ItemId, TabId};
use solstice_domain::page::Disposition;
use solstice_domain::workspace::{MAX_PANES, SplitSide};
use solstice_testkit::browser::Browser;

const PAGE: &str = "https://example.com/";
const LINK: &str = "https://link.example/";

fn preview(browser: &mut Browser, url: &str) -> TabId {
    browser.send(PreviewCommand::Open { url: url.into() });
    let tab = browser.window().preview.expect("a preview is open").tab;
    browser.load(tab, url, "Linked");
    tab
}

fn open_mini(browser: &mut Browser, url: &str) -> TabId {
    let (url, disposition) = (url.into(), Disposition::MiniWindow);
    browser.send(TabCommand::Open { url, disposition });
    browser.window().mini_tab.expect("a mini window is open")
}

/// Whether the engine opened or closed something since the last call.
fn pages_changed(browser: &mut Browser) -> bool {
    browser.take_effects().iter().any(|effect| {
        matches!(
            effect,
            Effect::Engine(EngineRequest::Open { .. } | EngineRequest::Close { .. })
        )
    })
}

#[test]
fn a_preview_floats_over_the_tab_without_being_one() {
    let mut browser = Browser::new();
    let opener = browser.open(PAGE);
    let tab = preview(&mut browser, LINK);
    assert_eq!(browser.active_tab(), Some(opener));
    assert!(browser.state().workspace.tab(tab).is_none());
    assert_eq!(browser.engine().visible_pages(), [opener, tab]);
    let rect = browser.state().preview_rect(browser.window());
    let size = browser.engine().page(tab).unwrap().size;
    assert_eq!((size.width, size.height), (rect.width, rect.height));
}

#[test]
fn a_closed_preview_leaves_nothing_behind() {
    let mut browser = Browser::new();
    let opener = browser.open(PAGE);
    preview(&mut browser, LINK);
    browser.send(PreviewCommand::Close);
    assert_eq!(browser.window().preview, None);
    assert_eq!(browser.engine().open_pages(), [opener]);
    assert_eq!(browser.state().workspace.archive(), []);
}

#[test]
fn a_preview_with_unsaved_changes_objects_to_closing() {
    let mut browser = Browser::new();
    browser.open(PAGE);
    let tab = preview(&mut browser, LINK);
    browser.leave_unsaved(tab);
    browser.send(PreviewCommand::Close);
    assert_eq!(browser.window().preview.unwrap().tab, tab);
    assert!(browser.state().page(tab).unwrap().closing);
}

#[test]
fn another_preview_takes_the_place_of_the_first() {
    let mut browser = Browser::new();
    let opener = browser.open(PAGE);
    preview(&mut browser, LINK);
    let second = preview(&mut browser, "https://second.example/");
    assert_eq!(browser.engine().open_pages(), [opener, second]);
}

#[test]
fn a_preview_leaves_with_the_tab_under_it() {
    let mut browser = Browser::new();
    let other = browser.open("https://other.example/");
    browser.open(PAGE);
    preview(&mut browser, LINK);
    browser.activate(other);
    assert_eq!(browser.window().preview, None);
    assert_eq!(browser.engine().open_pages().len(), 2);
}

#[test]
fn without_a_tab_under_it_the_address_opens_a_tab() {
    let mut browser = Browser::new();
    browser.send(PreviewCommand::Open { url: PAGE.into() });
    assert_eq!(browser.window().preview, None);
    let tab = browser.active_tab().unwrap();
    assert_eq!(browser.engine().page(tab).unwrap().url, PAGE);
}

#[test]
fn a_preview_kept_as_a_tab_does_not_load_again() {
    let mut browser = Browser::new();
    let opener = browser.open(PAGE);
    let tab = preview(&mut browser, LINK);
    browser.take_effects();
    browser.send(PreviewCommand::Keep);
    assert_eq!(browser.window().preview, None);
    assert_eq!(browser.active_tab(), Some(tab));
    let row = browser.state().workspace.tab(tab).unwrap();
    assert_eq!((row.url.as_str(), row.title.as_str()), (LINK, "Linked"));
    let today = &browser.state().workspace.spaces()[0].today;
    assert_eq!(*today, [ItemId::from(tab), opener.into()]);
    assert!(!pages_changed(&mut browser));
}

#[test]
fn a_preview_kept_in_a_split_stands_beside_its_opener() {
    let mut browser = Browser::new();
    let opener = browser.open(PAGE);
    let tab = preview(&mut browser, LINK);
    browser.take_effects();
    browser.send(PreviewCommand::KeepInSplit(SplitSide::Right));
    let split = browser.state().workspace.split_of(tab).unwrap();
    assert_eq!(split.panes, [opener, tab]);
    assert_eq!(browser.active_tab(), Some(tab));
    assert_eq!(browser.window().preview, None);
    assert!(!pages_changed(&mut browser));
}

#[test]
fn a_preview_stays_open_when_there_is_no_room_for_a_pane() {
    let mut browser = Browser::new();
    let first = browser.open(PAGE);
    for _ in 1..MAX_PANES {
        let tab = browser.open("https://pane.example/");
        let (target, side) = (first.into(), SplitSide::Right);
        browser.send(SplitCommand::With { target, tab, side });
    }
    let tab = preview(&mut browser, LINK);
    browser.send(PreviewCommand::KeepInSplit(SplitSide::Right));
    assert_eq!(browser.window().preview.unwrap().tab, tab);
    let full = Message::Problem(Problem::SplitFull);
    assert_eq!(browser.window().toasts[0].message, full);
}

#[test]
fn a_mini_window_shows_one_page_outside_any_space() {
    let mut browser = Browser::new();
    let main = browser.window_id();
    let below = browser.open(PAGE);
    let tab = open_mini(&mut browser, LINK);
    assert_ne!(browser.window_id(), main);
    assert_eq!(browser.window().kind, WindowKind::Mini);
    assert!(browser.state().workspace.tab(tab).is_none());
    assert_eq!(browser.engine().visible_pages(), [below, tab]);
}

#[test]
fn a_new_mini_window_asks_for_an_address_and_shows_it() {
    let mut browser = Browser::new();
    browser.send(WindowCommand::NewMini);
    let mini = browser.window_id();
    assert_eq!(browser.window().kind, WindowKind::Mini);
    assert!(browser.window().command_bar().is_some());
    let (url, disposition) = (PAGE.into(), Disposition::NewTab);
    browser.send(TabCommand::Open { url, disposition });
    assert_eq!(browser.window_id(), mini);
    assert_eq!(browser.window().overlay, None);
    let tab = browser.window().mini_tab.unwrap();
    assert_eq!(browser.engine().page(tab).unwrap().url, PAGE);
}

#[test]
fn a_mini_window_without_an_address_closes_with_its_bar() {
    let mut browser = Browser::new();
    let main = browser.window_id();
    browser.send(WindowCommand::NewMini);
    browser.send(Command::Dismiss);
    assert_eq!(browser.state().windows.len(), 1);
    assert_eq!(browser.window_id(), main);
}

#[test]
fn a_mini_window_with_a_page_survives_its_command_bar() {
    let mut browser = Browser::new();
    let tab = open_mini(&mut browser, PAGE);
    browser.send(CommandBarCommand::Close);
    browser.send(Command::Dismiss);
    assert_eq!(browser.window().mini_tab, Some(tab));
}

#[test]
fn the_page_of_a_mini_window_moves_to_a_space_without_loading_again() {
    let mut browser = Browser::new();
    let main = browser.window_id();
    let space = browser.window().space;
    let tab = open_mini(&mut browser, LINK);
    browser.take_effects();
    browser.send(PreviewCommand::SendToSpace(space));
    assert_eq!(browser.state().windows.len(), 1);
    assert_eq!(browser.window_id(), main);
    assert_eq!(browser.active_tab(), Some(tab));
    assert_eq!(browser.state().workspace.tab(tab).unwrap().url, LINK);
    assert!(!pages_changed(&mut browser));
}

#[test]
fn a_page_sent_to_a_space_opens_a_main_window_if_there_is_none() {
    let mut browser = Browser::new();
    let main = browser.window_id();
    let space = browser.window().space;
    let tab = open_mini(&mut browser, LINK);
    let mini = browser.window_id();
    browser.handle(Event::Window(main, WindowEvent::CloseRequested));
    browser.send_from(mini, PreviewCommand::SendToSpace(space));
    assert_eq!(browser.state().windows.len(), 1);
    assert_eq!(browser.window().kind, WindowKind::Main);
    assert_eq!(browser.active_tab(), Some(tab));
}

#[test]
fn closing_a_mini_window_closes_its_page() {
    let mut browser = Browser::new();
    let below = browser.open(PAGE);
    open_mini(&mut browser, LINK);
    browser.send(WindowCommand::Close);
    assert_eq!(browser.state().windows.len(), 1);
    assert_eq!(browser.engine().open_pages(), [below]);
}

#[test]
fn a_mini_window_with_unsaved_changes_waits_for_an_answer() {
    let mut browser = Browser::new();
    browser.open(PAGE);
    let tab = open_mini(&mut browser, LINK);
    browser.leave_unsaved(tab);
    browser.send(WindowCommand::Close);
    assert_eq!(browser.window().mini_tab, Some(tab));
    browser.send(WindowCommand::Close);
    assert_eq!(browser.state().windows.len(), 1);
}

#[test]
fn a_tab_asked_from_a_mini_window_opens_in_the_main_one() {
    let mut browser = Browser::new();
    let main = browser.window_id();
    open_mini(&mut browser, LINK);
    let (url, disposition) = (PAGE.into(), Disposition::NewTab);
    browser.send(TabCommand::Open { url, disposition });
    assert_eq!(browser.window_id(), main);
    let tab = browser.active_tab().unwrap();
    assert_eq!(browser.engine().page(tab).unwrap().url, PAGE);
    assert!(!matches!(
        browser.window().overlay,
        Some(Overlay::CommandBar(_))
    ));
}

#[test]
fn the_menu_of_a_previewed_page_leaves_with_the_preview() {
    let mut browser = Browser::new();
    browser.open(PAGE);
    let tab = preview(&mut browser, LINK);
    let target = ContextTarget::default();
    browser.report(EngineEvent::ContextMenu { tab, target });
    assert!(browser.window().page_menu.is_some());
    browser.send(PreviewCommand::Close);
    assert!(browser.window().page_menu.is_none());
}
