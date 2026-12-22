use super::*;
use solstice_application::effect::{Effect, FileRequest};
use solstice_application::event::StorageEvent;
use solstice_application::ports::engine::{EngineEvent, TransferState};
use solstice_domain::ids::DownloadId;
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
                dangerous: name.ends_with(".deb"),
            },
        );
        *state.downloads = files.collect();
    });
    download(browser, "harbour-at-dawn-original.tiff", Some(84_000_000));
}

/// A file comes for three seconds, two million bytes at a time.
fn download(browser: &mut Browser, name: &str, total_bytes: Option<u64>) {
    let tab = browser.open("https://harbour.example/photos");
    browser.report(EngineEvent::DownloadOffered {
        download: RUNNING,
        tab,
        url: format!("https://harbour.example/{name}"),
        file_name: name.into(),
        mime_type: "image/tiff".into(),
        total_bytes,
    });
    let ask = browser
        .take_effects()
        .into_iter()
        .find_map(|effect| match effect {
            Effect::Files(FileRequest::ListDirectory { ask, .. }) => Some(ask),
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
            state: TransferState::InProgress,
        });
    }
}
