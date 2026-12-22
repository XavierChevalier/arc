//! What is kept, what is not, and what other threads answer.

use crate::support::{Bench, START};
use solstice_app::headless::Errand;
use solstice_application::Command;
use solstice_application::features::toasts::{Message, Problem};
use solstice_application::features::windows::WindowCommand;
use solstice_application::ports::engine::EngineEvent;
use solstice_application::ports::storage::Assets as _;
use solstice_application::ports::system::{FetchPurpose, SystemEvent};
use solstice_domain::ids::TabId;
use solstice_domain::page::zoom_percent;
use solstice_domain::time::DAY;
use solstice_storage::FileAssets;
use std::fs;
use std::path::Path;

const PAGE: &str = "https://example.com/";

/// Whether a file below `directory` contains this text, or has it in its name.
fn mentions(directory: &Path, text: &str) -> bool {
    fs::read_dir(directory).unwrap().any(|entry| {
        let path = entry.unwrap().path();
        if path.is_dir() {
            return mentions(&path, text);
        }
        let content = fs::read(&path).unwrap_or_default();
        let found = content
            .windows(text.len())
            .any(|part| part == text.as_bytes());
        found || path.to_string_lossy().contains(text)
    })
}

fn addresses(bench: &Bench) -> Vec<String> {
    let workspace = &bench.browser.shell.state().workspace;
    workspace.tabs().map(|tab| tab.url.clone()).collect()
}

#[test]
fn a_relaunch_brings_the_tabs_and_the_one_on_screen_back() {
    let mut bench = Bench::new();
    bench.open("https://example.org/");
    let last = bench.open(PAGE);
    let bench = bench.relaunch();
    let addresses = addresses(&bench);
    for url in ["https://example.org/", PAGE] {
        assert!(addresses.iter().any(|known| known == url), "{addresses:?}");
    }
    let state = bench.browser.shell.state();
    assert_eq!(state.active_tab(bench.window()), Some(last));
}

/// Has the page of a tab say that the wheel made it one and a half times larger.
fn zoom_with_the_wheel(bench: &mut Bench, tab: TabId) {
    bench.report(EngineEvent::ZoomChanged { tab, factor: 1.5 });
    bench.settle();
}

#[test]
fn a_site_is_as_large_after_a_relaunch_as_it_was_before() {
    let mut bench = Bench::new();
    let tab = bench.open(PAGE);
    zoom_with_the_wheel(&mut bench, tab);
    let bench = bench.relaunch();
    let state = bench.browser.shell.state();
    assert_eq!(zoom_percent(state.zoom(tab)), 150);
}

#[test]
fn what_was_saved_before_zooms_were_still_opens() {
    let mut bench = Bench::new();
    let tab = bench.open(PAGE);
    zoom_with_the_wheel(&mut bench, tab);
    let root = bench.finish();
    let documents = root.path().join("data/documents");
    // An earlier version left everything but this.
    fs::remove_file(documents.join("zooms.json")).unwrap();
    let _ = fs::remove_file(documents.join("zooms.json.backup"));
    let bench = Bench::on(root);
    let state = bench.browser.shell.state();
    assert_eq!(state.active_tab(bench.window()), Some(tab));
    assert_eq!(zoom_percent(state.zoom(tab)), 100);
}

#[test]
fn a_private_window_leaves_nothing_on_disk() {
    let secret = "somewhere-secret.example";
    let mut bench = Bench::new();
    bench.open(PAGE);
    let window = bench.window_id();
    let browser = &mut bench.browser;
    let command = WindowCommand::NewPrivate;
    browser
        .shell
        .command(&mut browser.host, window, command.into());
    bench.settle();
    assert_ne!(bench.window_id(), window);
    let tab = bench.open(&format!("https://{secret}/"));
    zoom_with_the_wheel(&mut bench, tab);
    bench.run(10_000);
    let root = bench.finish();
    assert!(mentions(root.path(), "example.com"));
    assert!(!mentions(root.path(), secret));
}

#[test]
fn addresses_sent_by_the_system_are_opened() {
    let mut bench = Bench::new();
    let received = SystemEvent::AddressesReceived(vec![PAGE.into()]);
    bench.desk.report(received);
    bench.settle();
    let state = bench.browser.shell.state();
    let shown = state.active_tab(bench.window());
    assert_eq!(shown.and_then(|tab| state.address(tab)), Some(PAGE));
}

#[test]
fn a_filter_works_from_the_start_and_public_lists_are_asked_for() {
    let mut bench = Bench::new();
    assert_eq!(bench.script().filters, 1);
    let mut lists = Vec::new();
    // Another thread looks for the lists on the disk.
    while lists.is_empty() {
        bench.browser.step();
        lists = asked_lists(&bench);
        std::thread::yield_now();
    }
    assert_eq!(lists.len(), 2);
    assert!(lists.iter().all(|url| url.starts_with("https://")));
}

fn asked_lists(bench: &Bench) -> Vec<String> {
    bench.desk.take(|errand| match errand {
        Errand::Fetch(_, request) if request.purpose == FetchPurpose::FilterList => {
            Some(request.url.clone())
        }
        _ => None,
    })
}

#[test]
fn a_document_that_cannot_be_read_is_kept_aside_and_the_browser_starts() {
    let mut bench = Bench::new();
    bench.open(PAGE);
    let root = bench.finish();
    let mut damaged = 0;
    let documents = root.path().join("data/documents");
    for entry in fs::read_dir(&documents).unwrap() {
        let path = entry.unwrap().path();
        if path.is_file() && path.to_string_lossy().contains("workspace") {
            fs::write(path, "{").unwrap();
            damaged += 1;
        }
    }
    assert!(damaged > 0, "{documents:?}");
    let bench = Bench::on(root);
    assert!(!bench.browser.host.windows.is_empty());
}

#[test]
fn a_history_that_does_not_open_is_told_and_the_browser_starts() {
    let root = Bench::new().finish();
    let history = root.path().join("data/history.db");
    assert!(history.is_file());
    fs::remove_file(&history).unwrap();
    // Not even an administrator can write there.
    fs::create_dir(&history).unwrap();
    let bench = Bench::on(root);
    let mut toasts = bench.window().toasts.iter();
    let is_told =
        |message: &Message| matches!(message, Message::Problem(Problem::HistoryNotKept(_)));
    assert!(toasts.any(|toast| is_told(&toast.message)));
}

#[test]
fn the_images_of_a_board_that_cannot_be_read_are_never_deleted() {
    let root = Bench::new().finish();
    let documents = root.path().join("data/documents");
    fs::write(documents.join("board-7.json"), "{").unwrap();
    let pictures = root.path().join("data/assets");
    let assets = FileAssets::open(&pictures).unwrap();
    let picture = assets.store(b"seen on the board").unwrap();
    // The second launch no longer finds the board where it was.
    let root = Bench::on(root).relaunch().finish();
    assert!(mentions(&root.path().join("data/assets"), &picture));
}

#[test]
fn what_a_full_disk_refused_is_written_when_there_is_room_again() {
    let mut bench = Bench::new();
    let documents = bench.root.path().join("data/documents");
    let elsewhere = bench.root.path().join("elsewhere");
    fs::rename(&documents, &elsewhere).unwrap();
    fs::write(&documents, "in the way").unwrap();
    bench.open(PAGE);
    bench.run(10_000);
    fs::remove_file(&documents).unwrap();
    fs::rename(&elsewhere, &documents).unwrap();
    // Another thread writes, once the loop asks it to try again.
    while !mentions(&documents, "example.com") {
        bench.run(1_000);
        std::thread::yield_now();
    }
}

#[test]
fn a_browser_that_cannot_open_a_window_says_why_and_stops() {
    let root = tempfile::tempdir().unwrap();
    let bench = Bench::start(root, None, |host| host.is_full = true);
    assert!(bench.browser.host.has_quit);
    assert!(bench.browser.shell.failure().is_some());
}

#[test]
fn a_window_that_cannot_open_beside_another_is_no_reason_to_stop() {
    let mut bench = Bench::new();
    let window = bench.window_id();
    let browser = &mut bench.browser;
    browser.host.is_full = true;
    let more = Command::from(WindowCommand::New);
    browser.shell.command(&mut browser.host, window, more);
    bench.settle();
    let browser = &bench.browser;
    assert_eq!(browser.host.windows.len(), 1);
    assert!(!browser.host.has_quit);
    assert!(browser.shell.failure().is_none(), "it would stop later");
}

#[test]
fn days_can_pass_without_any_event() {
    let mut bench = Bench::new();
    let tab: TabId = bench.open(PAGE);
    bench.browser.host.clock.advance(3 * DAY);
    bench.settle();
    assert!(bench.browser.host.clock.now() > START);
    assert!(bench.browser.shell.state().page(tab).is_some());
}
