//! What remains of a visit: after a crash, after a launch, after a private window.

use crate::act::launch;
use crate::elements::{button, tab};
use crate::page::{Color, paper, sheet};
use crate::session::Session;
use solstice_application::state::WindowKind;
use solstice_testkit::web_server::Site;
use solstice_ui::input::Modifiers;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::{fs, process};

const HARBOR: Color = [40, 90, 170];
const ORCHARD: Color = [200, 60, 60];

fn town() -> Site {
    let counter = "<script>
        const visits = Number(document.cookie.split('=')[1] ?? 0) + 1;
        document.cookie = `visits=${visits}; max-age=100000`;
        document.title = `Orchard ${visits}`;</script>";
    Site::new()
        .page("/harbor", sheet("Harbor", HARBOR))
        .page("/orchard", paper("", ORCHARD, counter))
}

pub(crate) fn leave_two_tabs(directory: &Path) {
    let mut session = launch(directory, town());
    session.visit("/harbor", "Harbor");
    session.visit("/orchard", "Orchard 1");
    session.quit();
}

pub(crate) fn find_two_tabs(directory: &Path) {
    let mut session = launch(directory, town());
    // The page that was on screen is loaded again, with its cookies.
    session.wait_for_page("Orchard 2");
    session.wait_for_color(ORCHARD);
    session.click(tab("Harbor"));
    session.wait_for_page("Harbor");
    session.wait_for_color(HARBOR);
    session.quit();
}

/// The processes that run the pages of this browser.
fn renderers() -> Vec<String> {
    let entries = fs::read_dir("/proc").expect("the processes").flatten();
    let numbers = entries.filter_map(|entry| entry.file_name().into_string().ok());
    let ours = numbers.filter(|number| {
        let read = |file| fs::read_to_string(format!("/proc/{number}/{file}")).unwrap_or_default();
        // After the name between parentheses: the state, then the parent.
        let status = read("stat");
        let status = status.rsplit(')').next().unwrap_or_default();
        let parent = status.split_whitespace().nth(1).unwrap_or_default();
        read("cmdline").contains("--type=renderer") && descends_from_us(parent)
    });
    ours.collect()
}

fn descends_from_us(process: &str) -> bool {
    let mut process = process.to_owned();
    // Chromium starts its processes through another one.
    for _ in 0..4 {
        if process == process::id().to_string() {
            return true;
        }
        let status = fs::read_to_string(format!("/proc/{process}/stat")).unwrap_or_default();
        let status = status.rsplit(')').next().unwrap_or_default();
        let parent = status.split_whitespace().nth(1);
        process = parent.unwrap_or_default().to_owned();
    }
    false
}

pub(crate) fn a_crashed_page_can_be_opened_again(directory: &Path) {
    let mut session = launch(directory, town());
    session.visit("/harbor", "Harbor");
    session.wait_for_color(HARBOR);
    let victims = renderers();
    assert!(!victims.is_empty(), "no process runs the page");
    let killed = Command::new("kill").arg("-9").args(victims).status();
    assert!(killed.expect("a system with kill").success());
    session.find("This page stopped working");
    session.push("Try again");
    session.wait_for_page("Harbor");
    session.wait_for_color(HARBOR);
    session.quit();
}

fn files_under(directory: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(directory).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            files_under(&path, found);
        } else {
            found.push(path);
        }
    }
}

/// The files that speak of something.
fn files_about(directory: &Path, words: &str) -> Vec<PathBuf> {
    let mut files = Vec::new();
    files_under(directory, &mut files);
    files.retain(|file| {
        let content = fs::read(file).unwrap_or_default();
        let named = file.to_string_lossy().contains(words);
        named || content.windows(words.len()).any(|part| part == words.as_bytes())
    });
    files
}

fn open_private_window(session: &mut Session) {
    session.press(Modifiers { shift: true, ..Modifiers::CONTROL }, 'N');
    session.wait("a private window", |session| {
        (session.window().kind == WindowKind::Private).then_some(())
    });
}

pub(crate) fn a_private_window_leaves_no_trace(directory: &Path) {
    let script = "<script>localStorage.setItem('seen', document.title);
        document.cookie = `seen=${document.title}; max-age=100000`</script>";
    let site = Site::new()
        .page("/ordinary-visit", paper("Ordinary", HARBOR, script))
        .page("/discreet-visit", paper("Discreet", ORCHARD, script));
    let mut session = launch(directory, site);
    session.visit("/ordinary-visit", "Ordinary");
    open_private_window(&mut session);
    session.visit("/discreet-visit", "Discreet");
    session.wait_for_color(ORCHARD);
    session.press(Modifiers { shift: true, ..Modifiers::CONTROL }, 'W');
    session.wait("the end of the private window", |session| {
        (session.window().kind == WindowKind::Main).then_some(())
    });
    session.quit();
    let data = directory.join("data");
    // The search would find something if it was there.
    assert!(!files_about(&data, "ordinary-visit").is_empty());
    for words in ["discreet-visit", "Discreet"] {
        let traces = files_about(&data, words);
        assert!(traces.is_empty(), "{words} is still in {traces:?}");
    }
}

pub(crate) fn a_tab_closed_by_mistake_comes_back(directory: &Path) {
    let mut session = launch(directory, town());
    session.visit("/harbor", "Harbor");
    session.press(Modifiers::CONTROL, 'w');
    session.wait_until_gone(tab("Harbor"));
    session.press(Modifiers { shift: true, ..Modifiers::CONTROL }, 'T');
    session.wait_for_page("Harbor");
    session.find(button("Back"));
    session.quit();
}
