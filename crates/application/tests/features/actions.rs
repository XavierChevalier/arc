//! Named actions become the command that fits the window at that moment.

#![allow(clippy::unwrap_used, reason = "a helper that fails fails its test")]

mod page;
mod spaces;
mod splits;
mod tabs;
mod windows;

use solstice_application::effect::{KeyboardMove, SystemRequest, WindowRequest};
use solstice_application::features::actions::{command_for, is_available};
use solstice_application::features::browsing::PageCommand;
use solstice_application::features::command_bar::CommandBarCommand;
use solstice_application::features::find::FindCommand;
use solstice_application::features::folders::FolderCommand;
use solstice_application::features::library::LibraryCommand;
use solstice_application::features::media::{MiniPlayer, MiniPlayerCommand};
use solstice_application::features::preview::{Preview, PreviewCommand};
use solstice_application::features::settings::SettingsCommand;
use solstice_application::features::sidebar::{Renaming, SidebarCommand};
use solstice_application::features::spaces::SpaceCommand;
use solstice_application::features::splits::SplitCommand;
use solstice_application::features::tabs::TabCommand;
use solstice_application::features::toasts::Message;
use solstice_application::features::tweaks::TweakCommand;
use solstice_application::features::windows::WindowCommand;
use solstice_application::internal_page::{InternalPage, LibrarySection, SettingsSection};
use solstice_application::ports::engine::{EngineEvent, StorageKind};
use solstice_application::ports::system::{ClipboardContent, DefaultBrowser, SystemEvent};
use solstice_application::state::{LivePage, WindowKind};
use solstice_application::{Command, Documents, Effect};
use solstice_domain::ids::{ItemId, SpaceId, SplitId, TabId, TweakId};
use solstice_domain::layout::Corner;
use solstice_domain::omnibox::CommandBarMode;
use solstice_domain::page::{FindState, MAX_ZOOM, MIN_ZOOM, MediaState, Page};
use solstice_domain::shortcuts::{Platform, catalogue, ids};
use solstice_domain::tweaks::Tweak;
use solstice_domain::workspace::{ArchiveReason, Destination, SplitSide};
use solstice_testkit::browser::{Browser, START, boot_with};
use std::collections::BTreeSet;

fn command(browser: &Browser, id: &str) -> Option<Command> {
    command_for(browser.state(), browser.window(), id)
}

fn available(browser: &Browser) -> BTreeSet<&'static str> {
    catalogue()
        .map(|action| action.id)
        .filter(|id| is_available(browser.state(), browser.window(), id))
        .collect()
}

/// Changes what the engine reported about the page on screen.
fn with_page(browser: &mut Browser, change: impl FnOnce(&mut Page)) -> TabId {
    let tab = browser.active_tab().unwrap();
    browser.arrange(|state| change(&mut state.pages.get_mut(&tab).unwrap().page));
    tab
}

/// Shows the site of the page on screen at this size.
fn zoom(browser: &mut Browser, factor: f64) {
    let tab = browser.active_tab().unwrap();
    browser.report(EngineEvent::ZoomChanged { tab, factor });
}

#[expect(
    clippy::unnecessary_wraps,
    reason = "compared with what `command` returns"
)]
fn sent_to(tab: TabId, command: PageCommand) -> Option<Command> {
    Some(Command::Page(tab, command))
}

/// Two tabs side by side, `left` having the focus.
fn split(browser: &mut Browser, left: TabId, right: TabId) -> SplitId {
    browser.arrange(|state| {
        let mut ids = solstice_domain::ids::IdSequence::default();
        state.workspace.reserve_ids(&mut ids);
        let side = SplitSide::Right;
        let workspace = &mut state.workspace;
        workspace.split_with(&mut ids, left, right, side).unwrap();
    });
    browser.activate(left);
    browser.state().active_split(browser.window()).unwrap().id
}

/// A page floating above the tab on screen.
fn preview(browser: &mut Browser, url: &str) -> TabId {
    let (tab, opener) = (TabId(700), browser.active_tab());
    let (window, now) = (browser.window_id(), browser.now());
    browser.arrange(|state| {
        let profile = state.workspace.profiles()[0].id;
        let live = LivePage::new(tab, url, StorageKind::Persistent(profile), now);
        state.pages.insert(tab, live);
        let window = state.windows.get_mut(&window).unwrap();
        window.preview = Some(Preview { tab, opener });
    });
    tab
}

/// A mini window showing a page.
fn mini(browser: &mut Browser, url: &str) -> TabId {
    browser.send(WindowCommand::NewMini);
    let tab = TabId(800);
    let (window, now) = (browser.window_id(), browser.now());
    browser.arrange(|state| {
        let profile = state.workspace.profiles()[0].id;
        let live = LivePage::new(tab, url, StorageKind::Persistent(profile), now);
        state.pages.insert(tab, live);
        state.windows.get_mut(&window).unwrap().mini_tab = Some(tab);
    });
    tab
}

fn add_space(browser: &mut Browser) -> SpaceId {
    browser.send(SpaceCommand::StartCreating);
    browser.send(SpaceCommand::SaveDraft);
    browser.window().space
}

/// A browser where nearly everything can be done.
fn busy() -> Browser {
    let mut browser = Browser::new();
    let home = browser.window().space;
    for _ in 0..8 {
        add_space(&mut browser);
    }
    browser.send(SpaceCommand::Switch(home));
    let tabs: Vec<TabId> = (0..11)
        .map(|index| browser.open(&format!("https://site{index}.example/")))
        .collect();
    let now = browser.now();
    browser.arrange(|state| {
        let reason = ArchiveReason::Closed;
        state.workspace.archive_item(tabs[0], reason, now).unwrap();
        let tweak = Tweak::new(TweakId(900), "site5.example");
        state.tweaks.push(tweak);
        // Titles are tidy from the start: this can only be asked for after having refused it.
        state.settings.tidy_tab_titles = false;
    });
    browser.activate(tabs[4]);
    split(&mut browser, tabs[5], tabs[6]);
    with_page(&mut browser, |page| {
        page.can_go_back = true;
        page.can_go_forward = true;
        page.loading = true;
        page.find = Some(FindState {
            query: "bread".into(),
            ..FindState::default()
        });
        page.media = Some(MediaState {
            has_video: true,
            ..MediaState::default()
        });
    });
    zoom(&mut browser, 1.5);
    browser
}

#[test]
fn every_action_of_the_catalogue_can_be_done_somewhere() {
    let mut doable = available(&busy());

    // The first of nine spaces has no neighbour before it, and nobody goes where they are.
    let mut last_tab = busy();
    last_tab.send(Command::Action(ids::GO_TO_TAB[8]));
    doable.extend(available(&last_tab));
    let mut last_space = busy();
    let last = last_space.state().workspace.spaces()[8].id;
    last_space.send(SpaceCommand::Switch(last));
    doable.extend(available(&last_space));

    let mut pinned = Browser::new();
    let tab = pinned.open("https://example.com/");
    let space = pinned.window().space;
    pinned.arrange(|state| {
        state.workspace.toggle_pin(tab, space).unwrap();
        let elsewhere = "https://example.com/elsewhere";
        state.pages.get_mut(&tab).unwrap().page.url = elsewhere.into();
    });
    doable.extend(available(&pinned));

    let mut previewing = Browser::new();
    preview(&mut previewing, "https://example.com/");
    doable.extend(available(&previewing));

    let mut small = Browser::new();
    mini(&mut small, "https://example.com/");
    doable.extend(available(&small));

    let forgotten: Vec<_> = catalogue()
        .map(|action| action.id)
        .filter(|id| !doable.contains(id))
        .collect();
    assert_eq!(forgotten, [""; 0], "no command answers to these actions");
}

#[test]
fn an_unknown_action_is_not_available() {
    assert_eq!(command(&busy(), "teleport"), None);
}

#[test]
fn an_action_does_what_its_command_does() {
    let mut browser = Browser::new();
    browser.send(Command::Action(ids::TOGGLE_SIDEBAR));
    assert!(!browser.window().sidebar.docked);
    let folders = |browser: &Browser| browser.state().workspace.folders().count();
    browser.send(Command::Action(ids::NEW_FOLDER));
    assert_eq!(folders(&browser), 1);
}

#[test]
fn an_action_that_makes_no_sense_does_nothing() {
    let mut browser = Browser::new();
    browser.send(Command::Action(ids::DELETE_SPACE));
    // Not even an explanation: the menus did not offer it.
    assert_eq!(browser.window().toasts, []);
    assert_eq!(browser.state().workspace.spaces().len(), 1);
}

#[test]
fn an_empty_window_offers_nothing_about_tabs_or_pages() {
    let expected = BTreeSet::from([
        ids::NEW_TAB,
        ids::NEW_SPACE,
        ids::EDIT_SPACE,
        ids::NEW_FOLDER,
        ids::NEW_LIVE_FOLDER,
        ids::EDIT_ADDRESS,
        ids::SHOW_ACTIONS,
        ids::TOGGLE_SIDEBAR,
        ids::TOGGLE_TOOLBAR,
        // The keyboard goes round what is left: the sidebar, and the commands of the empty stage.
        ids::FOCUS_NEXT_PANE,
        ids::FOCUS_PREVIOUS_PANE,
        ids::FULL_SCREEN,
        ids::NEW_WINDOW,
        ids::NEW_PRIVATE_WINDOW,
        ids::NEW_MINI_WINDOW,
        ids::MINIMIZE_WINDOW,
        ids::CLOSE_WINDOW,
        ids::LIBRARY,
        ids::HISTORY,
        ids::DOWNLOADS,
        ids::ARCHIVE,
        ids::NEW_BOARD,
        ids::SETTINGS,
        ids::CLEAR_BROWSING_DATA,
        ids::IMPORT_DATA,
        ids::SET_DEFAULT_BROWSER,
        ids::QUIT,
    ]);
    assert_eq!(available(&Browser::new()), expected);
}

#[test]
fn a_page_of_the_browser_is_a_tab_but_not_a_web_page() {
    let mut browser = Browser::new();
    browser.send(LibraryCommand::Open(LibrarySection::Archive));
    let available = available(&browser);
    for id in [
        ids::CLOSE_TAB,
        ids::TOGGLE_PIN,
        ids::RENAME_TAB,
        ids::SPLIT_RIGHT,
    ] {
        assert!(available.contains(id), "{id}");
    }
    for id in [
        ids::ZOOM_IN,
        ids::RELOAD,
        ids::FIND,
        ids::PRINT,
        ids::CAPTURE,
        ids::DEVELOPER_TOOLS,
        ids::TOGGLE_MUTE,
        ids::COPY_ADDRESS,
        ids::COPY_CLEAN_ADDRESS,
        ids::NEW_TWEAK,
    ] {
        assert!(!available.contains(id), "{id}");
    }
}

#[test]
fn a_private_window_has_neither_history_nor_spaces_to_edit() {
    let mut browser = busy();
    browser.send(WindowCommand::NewPrivate);
    browser.open("https://example.com/");
    let available = available(&browser);
    for id in [ids::NEW_TAB, ids::CLOSE_TAB, ids::NEW_FOLDER, ids::ARCHIVE] {
        assert!(available.contains(id), "{id}");
    }
    for id in [
        ids::HISTORY,
        ids::NEW_SPACE,
        ids::EDIT_SPACE,
        ids::DELETE_SPACE,
        ids::NEXT_SPACE,
        ids::GO_TO_SPACE[1],
        ids::NEW_LIVE_FOLDER,
    ] {
        assert!(!available.contains(id), "{id}");
    }
}
