//! What remains of a visit: after a crash, after a launch, after a private window.

use crate::act::launch;
use crate::elements::{button, tab};
use crate::page::{Color, paper, sheet};
use crate::session::Session;
use solstice_application::state::WindowKind;
use solstice_testkit::web_server::{Response, Site};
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

/// A process as `/proc` tells it.
struct Process {
    number: String,
    parent: String,
    arguments: String,
}

impl Process {
    fn read(number: &str) -> Self {
        let read = |file| fs::read_to_string(format!("/proc/{number}/{file}")).unwrap_or_default();
        // After the name between parentheses: the state, then the parent.
        let status = read("stat");
        let status = status.rsplit(')').next().unwrap_or_default();
        Self {
            number: number.to_owned(),
            parent: status
                .split_whitespace()
                .nth(1)
                .unwrap_or_default()
                .to_owned(),
            arguments: read("cmdline"),
        }
    }

    /// Chromium copies a process that is ready to run pages, the zygote, for each site: the copies
    /// keep its command line. Another one, without a sandbox of its own, makes everything else.
    fn makes_pages(&self) -> bool {
        self.arguments.contains("--type=zygote") && !self.arguments.contains("--no-zygote-sandbox")
    }
}

/// The processes that run the pages of this browser. In the sandbox there is one more generation
/// between them and us, so they are the last of each line.
fn renderers() -> Vec<String> {
    let us = process::id().to_string();
    let entries = fs::read_dir("/proc").expect("the processes").flatten();
    let numbers = entries.filter_map(|entry| entry.file_name().into_string().ok());
    let all = numbers.map(|number| Process::read(&number));
    let makers: Vec<Process> = all.filter(Process::makes_pages).collect();
    let parent = |of: &Process| makers.iter().find(|other| other.number == of.parent);
    let copies = makers.iter().filter(|copy| {
        let mut first = parent(copy);
        while let Some(older) = first.and_then(parent) {
            first = Some(older);
        }
        let is_last = makers.iter().all(|other| other.parent != copy.number);
        is_last && first.is_some_and(|zygote| zygote.parent == us)
    });
    copies.map(|copy| copy.number.clone()).collect()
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

/// The files that speak of something. Chromium writes some texts with two bytes per letter.
fn files_about(directory: &Path, words: &str) -> Vec<PathBuf> {
    let narrow = words.as_bytes().to_vec();
    let wide: Vec<u8> = words.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let mut files = Vec::new();
    files_under(directory, &mut files);
    files.retain(|file| {
        let content = fs::read(file).unwrap_or_default();
        let named = file.to_string_lossy().contains(words);
        let has = |letters: &[u8]| content.windows(letters.len()).any(|part| part == letters);
        named || has(&narrow) || has(&wide)
    });
    files
}

fn open_private_window(session: &mut Session) {
    session.press(
        Modifiers {
            shift: true,
            ..Modifiers::CONTROL
        },
        'N',
    );
    session.wait("a private window", |session| {
        (session.window().kind == WindowKind::Private).then_some(())
    });
}

/// An icon that can be recognised in a file.
fn signed_icon(name: &str) -> Response {
    let drawing = format!(
        "<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 9 9'><!-- {name} -->
        <rect width='9' height='9' fill='rgb(255 0 255)'/></svg>"
    );
    Response::bytes("image/svg+xml", drawing)
}

pub(crate) fn a_private_window_leaves_no_trace(directory: &Path) {
    // Everything a page can have written somewhere.
    let habits = |icon: &str| {
        format!(
            "<link rel=icon href={icon}><script>const name = document.title;
            localStorage.setItem('seen', name); console.error(name);
            document.cookie = `seen=${{name}}; max-age=100000`;
            caches.open(name).then(cache => cache.put('/', new Response(name)));
            indexedDB.open(name).onupgradeneeded = event =>
                event.target.result.createObjectStore(name)</script>"
        )
    };
    let site = Site::new()
        .fixed("/ordinary.svg", signed_icon("Ordinary"))
        .fixed("/discreet.svg", signed_icon("Discreet"))
        .page(
            "/ordinary-visit",
            paper("Ordinary", HARBOR, &habits("/ordinary.svg")),
        )
        .page(
            "/discreet-visit",
            paper("Discreet", ORCHARD, &habits("/discreet.svg")),
        );
    let mut session = launch(directory, site);
    session.visit("/ordinary-visit", "Ordinary");
    session.wait_for_icon("Ordinary");
    open_private_window(&mut session);
    session.visit("/discreet-visit", "Discreet");
    session.wait_for_color(ORCHARD);
    session.wait_for_icon("Discreet");
    session.press(
        Modifiers {
            shift: true,
            ..Modifiers::CONTROL
        },
        'W',
    );
    session.wait("the end of the private window", |session| {
        (session.window().kind == WindowKind::Main).then_some(())
    });
    session.quit();
    let data = directory.join("data");
    // The search would find something if it was there.
    assert!(!files_about(&data, "ordinary-visit").is_empty());
    for words in ["discreet", "Discreet"] {
        let traces = files_about(&data, words);
        assert!(traces.is_empty(), "{words} is still in {traces:?}");
    }
}

pub(crate) fn a_tab_closed_by_mistake_comes_back(directory: &Path) {
    let mut session = launch(directory, town());
    session.visit("/harbor", "Harbor");
    session.press(Modifiers::CONTROL, 'w');
    session.wait_until_gone(tab("Harbor"));
    session.press(
        Modifiers {
            shift: true,
            ..Modifiers::CONTROL
        },
        'T',
    );
    session.wait_for_page("Harbor");
    session.find(button("Back"));
    session.quit();
}
