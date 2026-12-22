//! The files that came from the web, and those on their way.

#![allow(clippy::unwrap_used, reason = "a helper that fails fails its test")]

use super::*;
use solstice_application::effect::{Effect, FileRequest};
use solstice_application::event::{Event, StorageEvent, WindowEvent};
use solstice_application::features::downloads::DownloadCommand;
use solstice_application::features::windows::WindowCommand;
use solstice_application::ports::engine::{EngineEvent, TransferState};
use solstice_domain::ids::{DownloadId, TabId};
use solstice_domain::library::Download;

/// The one that really comes from a page, with a speed.
const RUNNING: DownloadId = DownloadId(799);

const FILES: [(&str, u64, u64, DownloadStatus, i64); 8] = [
    (
        "night-train.mp4",
        412_000_000,
        1_900_000_000,
        DownloadStatus::InProgress,
        3,
    ),
    (
        "tide-tables-2026.pdf",
        1_200_000,
        4_800_000,
        DownloadStatus::Paused,
        9,
    ),
    (
        "solstice-setup.deb",
        96_000_000,
        96_000_000,
        DownloadStatus::Completed,
        64,
    ),
    (
        "interview.flac",
        48_300_000,
        48_300_000,
        DownloadStatus::Completed,
        180,
    ),
    (
        "coastline-1693.zip",
        12_000_000,
        80_000_000,
        DownloadStatus::Interrupted,
        700,
    ),
    ("accounts.xlsx", 0, 80_000, DownloadStatus::Cancelled, 1_500),
    (
        "a-very-long-name-given-by-a-server-that-does-not-care-about-people-who-read-the-names-of-files-and-need-to-tell-them-apart-v2-final.docx",
        640_000,
        640_000,
        DownloadStatus::Completed,
        1_600,
    ),
    ("unknown", 12, 12, DownloadStatus::Completed, 4_500),
];

/// Files in every situation.
pub(super) fn fill(browser: &mut Browser) {
    browser.arrange(|state| {
        let files = FILES.iter().enumerate();
        let files = files.map(
            |(rank, (name, received, total, status, minutes))| Download {
                id: DownloadId(700 + rank as u64),
                url: format!("https://files.example/{name}"),
                file_name: (*name).into(),
                path: format!("/home/ada/Downloads/{name}").into(),
                mime_type: "application/octet-stream".into(),
                received_bytes: *received,
                total_bytes: Some(*total),
                status: *status,
                started_at: ago(0, *minutes),
                ended_at: None,
                dangerous: *name == "solstice-setup.deb",
            },
        );
        *state.downloads = files.collect();
    });
    download(browser, "harbour-at-dawn-original.tiff", Some(84_000_000));
}

/// A page of the harbour sends a file.
fn offer(browser: &mut Browser, name: &str, total_bytes: Option<u64>) -> TabId {
    let tab = browser.open("https://harbour.example/photos");
    browser.report(EngineEvent::DownloadOffered {
        download: RUNNING,
        tab,
        url: format!("https://harbour.example/{name}"),
        file_name: name.into(),
        mime_type: "image/tiff".into(),
        total_bytes,
    });
    tab
}

/// A file comes for three seconds, two million bytes at a time.
fn download(browser: &mut Browser, name: &str, total_bytes: Option<u64>) {
    offer(browser, name, total_bytes);
    let ask = browser
        .take_effects()
        .into_iter()
        .find_map(|effect| match effect {
            Effect::File(FileRequest::ListDirectory { ask, .. }) => Some(ask),
            _ => None,
        });
    let (ask, names) = (ask.unwrap(), Vec::new());
    browser.storage(StorageEvent::DirectoryListed { ask, names });
    for step in 0..4 {
        browser.advance(1_000);
        browser.report(EngineEvent::DownloadProgress {
            download: RUNNING,
            received_bytes: 2_000_000 * step,
            total_bytes,
            state: TransferState::Running,
        });
    }
}

fn files() -> Screen {
    let mut browser = Browser::new();
    fill(&mut browser);
    visit(&mut browser, "solstice://library/downloads");
    screen(browser)
}

fn row(name: &str) -> Query {
    role(Role::ListItem).containing(name)
}

fn file(rank: u64) -> DownloadId {
    DownloadId(700 + rank)
}

/// Clicks a button of a row, and tells what it asks for.
fn press(name: &str, control: &str) -> Vec<Command> {
    let mut screen = files();
    screen.hover(row(name));
    screen.click(button(control).within(row(name)));
    screen.take_messages()
}

#[test]
fn a_file_on_its_way_tells_its_speed_and_the_time_left() {
    let screen = files();
    let row = row("harbour-at-dawn-original.tiff");
    let progress = role(Role::ProgressIndicator).within(row.clone());
    assert!(screen.exists(progress));
    let told = screen.find(row).description.unwrap();
    // The spaces before the units do not break.
    let told = told.replace('\u{a0}', " ");
    assert_eq!(told, "6 MB of 84 MB · 2 MB/s · 39 s left");
}

#[test]
fn each_file_offers_what_makes_sense_for_it() {
    use DownloadCommand as C;
    let cases: [(&str, &str, C); 8] = [
        ("night-train.mp4", "Pause", C::Pause(file(0))),
        ("night-train.mp4", "Cancel the download", C::Cancel(file(0))),
        ("tide-tables-2026.pdf", "Resume", C::Resume(file(1))),
        ("interview.flac", "Show in its folder", C::Reveal(file(3))),
        ("interview.flac", "Open interview.flac", C::Open(file(3))),
        ("interview.flac", "Remove from the list", C::Remove(file(3))),
        ("coastline-1693.zip", "Download again", C::Retry(file(4))),
        ("accounts.xlsx", "Download again", C::Retry(file(5))),
    ];
    for (name, control, expected) in cases {
        assert_eq!(press(name, control), [expected.into()], "{control}, {name}");
    }
}

#[test]
fn a_file_that_can_run_code_is_marked_and_asks_before_it_opens() {
    let mut screen = files();
    let row = row("solstice-setup.deb");
    assert!(screen.exists(role(Role::Image).named("Can run code").within(row.clone())));
    screen.click(button("Open solstice-setup.deb").within(row));
    assert!(screen.exists(role(Role::Dialog)));
}

#[test]
fn clearing_the_list_keeps_the_files_on_their_way() {
    let mut screen = files();
    screen.click(button("Clear the list"));
    screen.settle();
    assert!(!screen.exists(row("interview.flac")));
    assert!(screen.exists(row("night-train.mp4")));
    assert!(screen.find(button("Clear the list")).disabled);
}

#[test]
fn files_of_private_windows_are_listed_in_those_only() {
    const SECRET: &str = "secret-garden.png";
    let mut browser = Browser::new();
    let open = browser.window_id();
    browser.send(WindowCommand::NewPrivate);
    download(&mut browser, SECRET, Some(8_000_000));
    visit(&mut browser, "solstice://library/downloads");
    let mut screen = screen(browser);
    assert!(screen.exists(row(SECRET)));
    screen.set(|browser| {
        browser.handle(Event::Window(open, WindowEvent::Focused(true)));
        visit(browser, "solstice://library/downloads");
        assert_eq!(browser.window_id(), open);
    });
    screen.settle();
    assert!(!screen.exists(row(SECRET)));
}

/// A site may send a file, then lead its tab to a page that people trust.
#[test]
fn a_question_about_a_file_names_the_site_that_sent_it() {
    let mut browser = Browser::new();
    let tab = offer(&mut browser, "update.sh", Some(4_000));
    browser.load(tab, "https://bank.example/", "Bank");
    let screen = screen(browser);
    let question = screen.dump();
    let question: Vec<_> = question
        .lines()
        .filter(|line| line.contains("harbour.example"))
        .collect();
    assert!(!question.is_empty(), "{}", screen.dump());
}
