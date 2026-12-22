use super::checks;
use crate::server::Response;
use crate::session::{Outcome, STORAGE, Session, ensure};
use solstice_application::ports::engine::{
    Button, EngineEvent, EngineRequest, Modifiers, StorageKind, TransferState,
};
use solstice_domain::ids::{DownloadId, ProfileId, TabId};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Sender};

checks![
    a_download_waits_for_a_place_and_arrives_complete,
    the_application_can_ask_for_a_download,
    a_download_can_be_paused_and_resumed,
    a_download_can_be_paused_as_soon_as_it_has_a_place,
    a_download_can_be_cancelled,
    a_refused_download_leaves_nothing,
    a_download_outlives_its_page,
    a_download_outlives_a_page_closed_at_once,
    a_download_outlives_the_tab_a_link_opened_for_it,
    a_lost_connection_interrupts_the_download,
    the_name_of_a_file_cannot_leave_its_directory,
];

const SIZE: usize = 1_000_000;

struct Offer {
    download: DownloadId,
    tab: TabId,
    file_name: String,
    mime_type: String,
    total_bytes: Option<u64>,
}

fn file() -> Vec<u8> {
    (0..SIZE)
        .map(|index| u8::try_from(index % 251).unwrap_or_default())
        .collect()
}

/// A file whose second half arrives when the sender speaks, or goes away.
fn slow_file(session: &mut Session, path: &str) -> Sender<()> {
    file_in_parts(session, path, 2)
}

/// A file of which one more part arrives each time the sender speaks, and the rest when it goes
/// away.
fn file_in_parts(session: &mut Session, path: &str, parts: usize) -> Sender<()> {
    let (gate, opened) = mpsc::channel();
    let response = Response::of("application/octet-stream", file()).in_parts(parts, opened);
    session.publish(path, response);
    gate
}

fn offered(session: &mut Session) -> Result<Offer, String> {
    session.event("the offer of a file", |event| match event {
        EngineEvent::DownloadOffered {
            download,
            tab,
            file_name,
            mime_type,
            total_bytes,
            ..
        } => Some(Offer {
            download: *download,
            tab: *tab,
            file_name: file_name.clone(),
            mime_type: mime_type.clone(),
            total_bytes: *total_bytes,
        }),
        _ => None,
    })
}

fn state(
    session: &mut Session,
    download: DownloadId,
    wanted: TransferState,
) -> Result<u64, String> {
    session.event(
        &format!("the download to be {wanted:?}"),
        |event| match event {
            EngineEvent::DownloadProgress {
                download: d,
                state,
                received_bytes,
                ..
            } if *d == download && *state == wanted => Some(*received_bytes),
            _ => None,
        },
    )
}

/// Shows a page and asks for a file from there, then gives it a place.
fn begin(session: &mut Session, path: &str) -> Result<(Offer, PathBuf), String> {
    let tab = session.show(&format!("{path}-page"), "<p>downloads</p>")?;
    let url = session.server.address("127.0.0.1", path);
    session.request(EngineRequest::Download { tab, url });
    let offer = offered(session)?;
    let place = session.directory.join(path.trim_start_matches('/'));
    session.request(EngineRequest::AcceptDownload {
        download: offer.download,
        path: place.clone(),
    });
    Ok((offer, place))
}

fn complete(place: &Path) -> Outcome {
    let written = std::fs::read(place).map_err(|error| error.to_string())?;
    ensure!(
        written == file(),
        "{} bytes were written, not the file",
        written.len()
    );
    Ok(())
}

fn a_download_waits_for_a_place_and_arrives_complete(session: &mut Session) -> Outcome {
    let response = Response::of("application/zip", file()).with(
        "Content-Disposition",
        "attachment; filename=\"summer holidays.zip\"",
    );
    session.publish("/archive", response);
    let tab = session.show(
        "/get",
        "<a href='/archive' style='position:fixed;left:0;top:0'>get</a>",
    )?;
    session.click(tab, 8.0, 8.0);
    let offer = offered(session)?;
    ensure!(offer.tab == tab, "offered to another tab");
    ensure!(
        offer.file_name == "summer holidays.zip",
        "called {}",
        offer.file_name
    );
    ensure!(
        offer.mime_type == "application/zip",
        "is a {}",
        offer.mime_type
    );
    ensure!(
        offer.total_bytes == Some(SIZE as u64),
        "has {:?} bytes",
        offer.total_bytes
    );
    session.never("progress without a place", |event| {
        matches!(event, EngineEvent::DownloadProgress { .. }).then_some(())
    })?;
    let place = session.directory.join("chosen by the user.zip");
    session.request(EngineRequest::AcceptDownload {
        download: offer.download,
        path: place.clone(),
    });
    let received = state(session, offer.download, TransferState::Completed)?;
    ensure!(received == SIZE as u64, "{received} bytes were counted");
    complete(&place)
}

fn the_application_can_ask_for_a_download(session: &mut Session) -> Outcome {
    // Something Chromium would show rather than save.
    session.publish("/picture.txt", Response::of("text/plain", file()));
    let (offer, place) = begin(session, "/picture.txt")?;
    ensure!(
        offer.file_name == "picture.txt",
        "called {}",
        offer.file_name
    );
    state(session, offer.download, TransferState::Completed)?;
    complete(&place)
}

fn a_download_can_be_paused_and_resumed(session: &mut Session) -> Outcome {
    let gate = slow_file(session, "/paused");
    let (offer, place) = begin(session, "/paused")?;
    // Well under way: the first half arrived.
    session.event("half of the file", |event| {
        matches!(event, EngineEvent::DownloadProgress { received_bytes, .. }
            if *received_bytes == SIZE as u64 / 2)
        .then_some(())
    })?;
    session.request(EngineRequest::PauseDownload(offer.download));
    state(session, offer.download, TransferState::Paused)?;
    drop(gate);
    goes_on_once_resumed(session, &offer, &place)
}

fn goes_on_once_resumed(session: &mut Session, offer: &Offer, place: &Path) -> Outcome {
    session.never("the end of a paused download", |event| {
        matches!(
            event,
            EngineEvent::DownloadProgress {
                state: TransferState::Completed,
                ..
            }
        )
        .then_some(())
    })?;
    session.request(EngineRequest::ResumeDownload(offer.download));
    state(session, offer.download, TransferState::Completed)?;
    complete(place)
}

/// Chromium may lose an order it receives while it gives the file its name, and only shows it by
/// what it goes on receiving.
fn a_download_can_be_paused_as_soon_as_it_has_a_place(session: &mut Session) -> Outcome {
    let gate = file_in_parts(session, "/paused-early", 3);
    let (offer, place) = begin(session, "/paused-early")?;
    session.request(EngineRequest::PauseDownload(offer.download));
    state(session, offer.download, TransferState::Paused)?;
    gate.send(()).map_err(|error| error.to_string())?;
    // Chromium counts twice a second.
    for _ in 0..3 {
        session.never("an end without the last part", |event| {
            matches!(event, EngineEvent::DownloadProgress { received_bytes, .. }
                if *received_bytes == SIZE as u64)
            .then_some(())
        })?;
    }
    drop(gate);
    goes_on_once_resumed(session, &offer, &place)
}

fn a_download_can_be_cancelled(session: &mut Session) -> Outcome {
    let _gate = slow_file(session, "/cancelled");
    let (offer, place) = begin(session, "/cancelled")?;
    state(session, offer.download, TransferState::Running)?;
    session.request(EngineRequest::CancelDownload(offer.download));
    state(session, offer.download, TransferState::Cancelled)?;
    // Chromium cleans up on another thread, after it said so.
    session.wait("what was received to be deleted", |_| {
        (!has_traces(&place)).then_some(())
    })
}

/// Whether the file is there, whole or under the name it has while it is being received.
fn has_traces(place: &Path) -> bool {
    let name = place
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    let siblings = place
        .parent()
        .and_then(|directory| std::fs::read_dir(directory).ok());
    let mut names = siblings
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.file_name());
    names.any(|sibling| sibling.to_string_lossy().starts_with(&name))
}

fn a_refused_download_leaves_nothing(session: &mut Session) -> Outcome {
    session.publish("/refused", Response::of("application/zip", file()));
    let tab = session.show("/refuse", "<p>downloads</p>")?;
    let url = session.server.address("127.0.0.1", "/refused");
    session.request(EngineRequest::Download { tab, url });
    let offer = offered(session)?;
    session.request(EngineRequest::CancelDownload(offer.download));
    state(session, offer.download, TransferState::Cancelled)?;
    Ok(())
}

fn a_download_outlives_its_page(session: &mut Session) -> Outcome {
    let gate = slow_file(session, "/outlives");
    let (offer, place) = begin(session, "/outlives")?;
    state(session, offer.download, TransferState::Running)?;
    let tab = offer.tab;
    session.request(EngineRequest::Close { tab });
    session.event("the page to close", |event| {
        matches!(event, EngineEvent::Closed { tab: t } if *t == tab).then_some(())
    })?;
    drop(gate);
    state(session, offer.download, TransferState::Completed)?;
    complete(&place)
}

/// Gives the file a place and closes the page in the same breath.
fn accept_and_close(session: &mut Session, path: &str) -> Outcome {
    let offer = offered(session)?;
    let place = session.directory.join(path.trim_start_matches('/'));
    session.request(EngineRequest::AcceptDownload {
        download: offer.download,
        path: place.clone(),
    });
    session.request(EngineRequest::Close { tab: offer.tab });
    state(session, offer.download, TransferState::Completed)?;
    complete(&place)
}

fn a_download_outlives_a_page_closed_at_once(session: &mut Session) -> Outcome {
    let response = Response::of("application/zip", file());
    session.publish("/at-once", response);
    let url = session.server.address("127.0.0.1", "/at-once");
    session.open_in(&url, STORAGE);
    accept_and_close(session, "/at-once")
}

fn a_download_outlives_the_tab_a_link_opened_for_it(session: &mut Session) -> Outcome {
    let response = Response::of("application/zip", file());
    session.publish("/linked", response);
    let tab = session.show(
        "/linking",
        "<a href='/linked' target=_blank style='position:fixed;left:0;top:0'>get</a>",
    )?;
    session.click(tab, 8.0, 8.0);
    let url = session.event("a page to open", |event| match event {
        EngineEvent::OpenRequested { url, .. } => Some(url.clone()),
        _ => None,
    })?;
    session.open_in(&url, STORAGE);
    accept_and_close(session, "/linked")
}

fn a_lost_connection_interrupts_the_download(session: &mut Session) -> Outcome {
    let response = Response::of("application/zip", file()).cut_short();
    session.publish("/lost", response);
    let (offer, _) = begin(session, "/lost")?;
    state(session, offer.download, TransferState::Interrupted)?;
    // Chromium tried again on its own; the user is not asked a second time.
    session.never("another offer", |event| {
        matches!(event, EngineEvent::DownloadOffered { .. }).then_some(())
    })
}

fn the_name_of_a_file_cannot_leave_its_directory(session: &mut Session) -> Outcome {
    let response = Response::of("application/zip", "x").with(
        "Content-Disposition",
        "attachment; filename=\"../../.bashrc\"",
    );
    session.publish("/escape", response);
    let url = session
        .server
        .page("/escape-page", "<a download href='/escape'>x</a>");
    let tab = session.open_in(&url, StorageKind::Ephemeral(ProfileId(1)));
    session.loaded(tab)?;
    ensure!(
        STORAGE != StorageKind::Ephemeral(ProfileId(1)),
        "the storages must differ"
    );
    let url = session.server.address("127.0.0.1", "/escape");
    session.request(EngineRequest::Download { tab, url });
    let offer = offered(session)?;
    ensure!(
        !offer.file_name.contains(['/', '\\']),
        "called {}",
        offer.file_name
    );
    ensure!(
        !offer.file_name.starts_with('.'),
        "called {}",
        offer.file_name
    );
    // Alt and a click save a link, like the menu of the application does.
    let html = "<a href='/escape' style='position:fixed;left:0;top:0'>save</a>";
    let tab = session.show("/alt", html)?;
    let modifiers = Modifiers {
        alt: true,
        ..Modifiers::default()
    };
    session.click_with(tab, 8.0, 8.0, Button::Left, modifiers);
    offered(session).map(|_| ())
}
