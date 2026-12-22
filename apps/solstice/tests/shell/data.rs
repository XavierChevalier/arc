//! What is kept, what is not, and what other threads answer.

use crate::support::{Bench, START};
use solstice_app::headless::Errand;
use solstice_application::features::windows::WindowCommand;
use solstice_application::ports::system::{FetchPurpose, SystemEvent};
use solstice_domain::ids::TabId;
use solstice_domain::time::DAY;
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
    bench.open(&format!("https://{secret}/"));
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
fn a_browser_that_cannot_open_a_window_says_why_and_stops() {
    let root = tempfile::tempdir().unwrap();
    let bench = Bench::start(root, None, |host| host.is_full = true);
    assert!(bench.browser.host.has_quit);
    assert!(bench.browser.shell.failure().is_some());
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
