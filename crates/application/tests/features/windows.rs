//! Opening, closing and leaving windows.

#![expect(
    clippy::unwrap_used,
    reason = "a test that goes wrong should stop at once"
)]

mod dismissing;
mod last_window;
mod leaving;

use solstice_application::effect::WindowRequest;
use solstice_application::event::WindowEvent;
use solstice_application::features::actions::is_available_without_window;
use solstice_application::features::tabs::TabCommand;
use solstice_application::features::tweaks::TweakCommand;
use solstice_application::features::windows::WindowCommand;
use solstice_application::ports::engine::{EngineEvent, StorageKind};
use solstice_application::state::{Overlay, Question};
use solstice_application::{Command, Documents, Effect, Event};
use solstice_domain::ids::{DownloadId, ProfileId, TabId, WindowId};
use solstice_domain::library::{Download, DownloadStatus};
use solstice_domain::permissions::{PermissionDecision, PermissionKind};
use solstice_domain::shortcuts::{Platform, ids};
use solstice_domain::time::DAY;
use solstice_testkit::browser::{Browser, START, boot_with};

const PAGE: &str = "https://example.com/";

/// A browser on macOS, where an application outlives its windows.
fn on_macos() -> Browser {
    let mut boot = boot_with(Documents::default());
    boot.environment.platform = Platform::MacOs;
    Browser::boot(boot, START)
}

fn download(browser: &mut Browser, status: DownloadStatus) {
    browser.arrange(|state| {
        state.downloads.push(Download {
            id: DownloadId(900),
            url: "https://example.com/film.mp4".into(),
            file_name: "film.mp4".into(),
            path: "/home/ada/Downloads/film.mp4".into(),
            mime_type: "video/mp4".into(),
            received_bytes: 10,
            total_bytes: Some(100),
            status,
            started_at: START,
            ended_at: None,
            dangerous: false,
        });
    });
    browser.take_effects();
}

fn quits(browser: &mut Browser) -> bool {
    browser.take_effects().contains(&Effect::Quit)
}

fn question(browser: &Browser) -> Option<Question> {
    match &browser.window().overlay {
        Some(Overlay::Confirm(confirmation)) => Some(confirmation.question.clone()),
        _ => None,
    }
}

fn private_profile(browser: &Browser) -> ProfileId {
    browser.state().private.as_ref().unwrap().profiles()[0].id
}

#[test]
fn a_new_window_shows_the_space_of_the_one_it_comes_from() {
    let mut browser = Browser::new();
    let first = browser.window_id();
    browser.arrange(|state| state.windows.get_mut(&first).unwrap().sidebar.width = 300.0);
    browser.send(WindowCommand::New);
    assert_ne!(browser.window_id(), first);
    let (new, old) = (browser.window(), browser.state().window(first).unwrap());
    assert_eq!(new.space, old.space);
    assert!((new.sidebar.width - 300.0).abs() < f32::EPSILON);
    assert_eq!(browser.active_tab(), None);
}

#[test]
fn a_new_window_asks_at_once_where_to_go() {
    for command in [WindowCommand::New, WindowCommand::NewPrivate] {
        let mut browser = Browser::new();
        let first = browser.window_id();
        browser.send(command);
        let bar = |window| browser.state().window(window).unwrap().overlay.clone();
        assert!(matches!(
            bar(browser.window_id()),
            Some(Overlay::CommandBar(_))
        ));
        assert_eq!(bar(first), None);
    }
}

#[test]
fn closing_one_window_among_others_keeps_its_tabs() {
    let mut browser = Browser::new();
    let first = browser.window_id();
    let tab = browser.open(PAGE);
    browser.send(WindowCommand::New);
    browser.take_effects();
    browser.send_from(first, WindowCommand::Close);
    assert_eq!(browser.state().windows.len(), 1);
    assert!(browser.state().workspace.tab(tab).is_some());
    let effects = browser.take_effects();
    assert!(effects.contains(&Effect::Window(first, WindowRequest::Close)));
    assert!(!effects.contains(&Effect::Quit));
}

#[test]
fn the_buttons_of_a_window_go_to_the_system() {
    let mut browser = Browser::new();
    let window = browser.window_id();
    browser.take_effects();
    let cases = [
        (WindowCommand::Minimize, WindowRequest::Minimize),
        (
            WindowCommand::ToggleMaximized,
            WindowRequest::ToggleMaximized,
        ),
        (
            WindowCommand::ToggleFullscreen,
            WindowRequest::SetFullscreen(true),
        ),
        (WindowCommand::StartMoving, WindowRequest::StartMoving),
    ];
    for (command, request) in cases {
        browser.send(command);
        assert_eq!(browser.take_effects(), [Effect::Window(window, request)]);
    }
    browser.send(WindowCommand::Focus(WindowId(9_999)));
    assert_eq!(browser.take_effects(), []);
}

#[test]
fn a_tab_shown_in_two_windows_belongs_to_the_one_used_last() {
    let mut browser = Browser::new();
    let first = browser.window_id();
    let tab = browser.open(PAGE);
    browser.send(WindowCommand::New);
    let second = browser.window_id();
    browser.activate(tab);
    assert_eq!(browser.state().shown_in(tab), Some(second));
    browser.send(WindowCommand::Focus(first));
    assert_eq!(browser.state().shown_in(tab), Some(first));
    assert_eq!(browser.engine().open_pages(), [tab]);
}

#[test]
fn a_tab_closed_in_one_window_is_replaced_in_the_others() {
    let mut browser = Browser::new();
    let first = browser.window_id();
    let other = browser.open("https://other.example/");
    let tab = browser.open(PAGE);
    browser.send(WindowCommand::New);
    browser.activate(tab);
    browser.send(TabCommand::Close(tab.into()));
    let first = browser.state().window(first).unwrap();
    assert_eq!(browser.state().active_tab(first), Some(other));
}

#[test]
fn private_tabs_are_forgotten_with_the_last_private_window() {
    let mut browser = Browser::new();
    browser.send(WindowCommand::NewPrivate);
    let first = browser.window_id();
    let secret = browser.open("https://secret.example/");
    browser.send(WindowCommand::NewPrivate);
    browser.send(WindowCommand::Close);
    assert!(browser.engine().page(secret).is_some());
    browser.send_from(first, WindowCommand::Close);
    assert!(browser.state().private.is_none());
    assert_eq!(browser.engine().open_pages(), []);
}

#[test]
fn what_private_sites_were_allowed_is_forgotten() {
    let mut browser = Browser::new();
    browser.send(WindowCommand::NewPrivate);
    let profile = private_profile(&browser);
    browser.arrange(|state| {
        let origin = "https://secret.example";
        let kind = PermissionKind::Notifications;
        let decision = PermissionDecision::Allow;
        state.grants.set(profile, origin, kind, decision).unwrap();
    });
    browser.send(WindowCommand::Close);
    let grants = &browser.documents().grants;
    assert_eq!(grants.for_profile(profile).count(), 0);
}

#[test]
fn an_editor_opened_over_a_private_page_writes_its_address_nowhere() {
    let mut browser = Browser::new();
    browser.send(WindowCommand::NewPrivate);
    let tab = browser.open("https://example.com/");
    browser.send(TweakCommand::Edit(tab));
    assert!(browser.window().tweak_editor.is_some());
    assert_eq!(browser.documents().tweaks, []);
}

#[test]
fn the_next_private_window_shares_nothing_with_the_last() {
    let mut browser = Browser::new();
    browser.send(WindowCommand::NewPrivate);
    let before = private_profile(&browser);
    browser.send(WindowCommand::Close);
    browser.send(WindowCommand::NewPrivate);
    let tab = browser.open(PAGE);
    let storage = browser.engine().page(tab).unwrap().storage;
    assert_eq!(storage, StorageKind::Ephemeral(private_profile(&browser)));
    assert_ne!(storage, StorageKind::Ephemeral(before));
}

#[test]
fn on_macos_the_browser_outlives_its_windows() {
    let mut browser = on_macos();
    let tab = browser.open(PAGE);
    browser.take_effects();
    browser.send(WindowCommand::Close);
    assert!(!quits(&mut browser));
    // Nothing plays or works behind the back of the user.
    assert_eq!(browser.engine().open_pages(), []);
    browser.handle(Event::Command(WindowId(0), WindowCommand::New.into()));
    assert_eq!(browser.state().windows.len(), 1);
    assert!(browser.state().workspace.tab(tab).is_some());
}

#[test]
fn on_macos_a_file_that_is_still_coming_does_not_hold_the_window() {
    let mut browser = on_macos();
    download(&mut browser, DownloadStatus::InProgress);
    browser.send(WindowCommand::Close);
    assert!(browser.state().windows.is_empty());
}

#[test]
fn quitting_asks_first_while_files_are_coming() {
    let mut browser = Browser::new();
    download(&mut browser, DownloadStatus::InProgress);
    browser.send(WindowCommand::Quit);
    assert!(!quits(&mut browser));
    let count = 1;
    assert_eq!(
        question(&browser),
        Some(Question::QuitDuringDownloads { count })
    );
    browser.send(Command::Confirm(false));
    assert!(!quits(&mut browser));
    browser.send(WindowCommand::Quit);
    browser.send(Command::Confirm(true));
    assert!(quits(&mut browser));
}

#[test]
fn quitting_does_not_wait_for_files_that_are_over() {
    for status in [DownloadStatus::Completed, DownloadStatus::Interrupted] {
        let mut browser = Browser::new();
        download(&mut browser, status);
        browser.send(WindowCommand::Quit);
        assert!(quits(&mut browser));
    }
}

#[test]
fn closing_the_last_window_asks_first_while_files_are_coming() {
    let mut browser = Browser::new();
    let window = browser.window_id();
    download(&mut browser, DownloadStatus::InProgress);
    browser.handle(Event::Window(window, WindowEvent::CloseRequested));
    assert!(!quits(&mut browser));
    assert_eq!(browser.state().windows.len(), 1);
    assert!(question(&browser).is_some());
}

#[test]
fn a_last_mini_window_that_leaves_ends_the_browser_too() {
    let mut browser = Browser::new();
    let main = browser.window_id();
    browser.send(WindowCommand::NewMini);
    browser.send_from(main, WindowCommand::Close);
    browser.take_effects();
    browser.send(Command::Dismiss);
    assert!(quits(&mut browser));
}

#[test]
fn a_deleted_space_leaves_no_window_without_one() {
    let mut browser = Browser::new();
    let home = browser.window().space;
    let work = super::tabs::add_space(&mut browser, "Work", true);
    let window = browser.window_id();
    browser.arrange(|state| {
        state.windows.get_mut(&window).unwrap().space = work;
        state.workspace.delete_space(work, START).unwrap();
    });
    browser.handle(Event::Tick);
    assert_eq!(browser.window().space, home);
}

#[test]
fn the_system_moves_and_focuses_windows() {
    let mut browser = Browser::new();
    let first = browser.window_id();
    browser.send(WindowCommand::New);
    let second = browser.window_id();
    browser.handle(Event::Window(second, WindowEvent::Focused(false)));
    assert!(!browser.state().window(second).unwrap().focused);
    browser.handle(Event::Window(first, WindowEvent::Focused(true)));
    assert_eq!(browser.window_id(), first);
}

#[test]
fn a_page_closing_in_a_window_that_left_is_harmless() {
    let mut browser = Browser::new();
    browser.send(WindowCommand::NewPrivate);
    let tab = browser.open(PAGE);
    browser.leave_unsaved(tab);
    browser.send(WindowCommand::Close);
    browser.report(EngineEvent::Closed { tab });
    browser.report(EngineEvent::Closed { tab: TabId(9_999) });
    assert_eq!(browser.state().prompts, []);
    assert_eq!(browser.engine().open_pages(), []);
}

#[test]
fn on_macos_quitting_without_a_window_opens_one_to_ask() {
    let mut browser = on_macos();
    let window = browser.window_id();
    browser.send(WindowCommand::Close);
    assert_eq!(browser.state().windows.len(), 0);
    download(&mut browser, DownloadStatus::InProgress);
    browser.send_from(window, WindowCommand::Quit);
    assert!(!quits(&mut browser));
    let count = 1;
    let asked = Some(Question::QuitDuringDownloads { count });
    assert_eq!(question(&browser), asked);
}

#[test]
fn only_what_needs_no_window_is_offered_without_one() {
    for (action, offered) in [
        (ids::NEW_WINDOW, true),
        (ids::NEW_PRIVATE_WINDOW, true),
        (ids::QUIT, true),
        (ids::FULL_SCREEN, false),
        (ids::RELOAD, false),
    ] {
        assert_eq!(is_available_without_window(action), offered, "{action}");
    }
}

#[test]
fn the_user_or_the_system_can_ask_for_less_motion() {
    for (user, system) in [(false, false), (true, false), (false, true)] {
        let mut browser = Browser::new();
        browser.arrange(|state| {
            state.settings.reduce_motion = user;
            state.system.reduced_motion = system;
        });
        assert_eq!(browser.state().reduced_motion(), user || system);
    }
}

#[test]
fn a_tab_seen_again_is_only_once_among_the_recent_ones() {
    let mut browser = Browser::new();
    let first = browser.open(PAGE);
    let second = browser.open("https://example.org/");
    browser.activate(first);
    assert_eq!(browser.window().recent, [first, second]);
}

#[test]
fn the_pages_of_a_window_nobody_sees_rest_until_it_is_seen_again() {
    let mut browser = Browser::new();
    let tab = browser.open(PAGE);
    let window = browser.window_id();
    assert_eq!(browser.engine().visible_pages(), [tab]);
    browser.handle(Event::Window(window, WindowEvent::Covered(true)));
    assert_eq!(browser.engine().visible_pages(), []);
    browser.advance(10 * DAY);
    assert_eq!(browser.engine().open_pages(), [tab], "it is still in use");
    browser.handle(Event::Window(window, WindowEvent::Covered(false)));
    assert_eq!(browser.engine().visible_pages(), [tab]);
}
