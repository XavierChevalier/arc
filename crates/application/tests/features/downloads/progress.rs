//! Transfers under way, and how they end.

use super::*;

#[test]
fn the_speed_and_the_time_left_come_from_what_was_received() {
    let (mut browser, _) = receiving();
    for step in 0..=4 {
        progress(&mut browser, FILE, step * 100, TransferState::Running);
        browser.advance(1_000);
    }
    let state = browser.state();
    // A second passed since the last report, so the pace has begun to fall.
    let speed = state.transfers.speed(FILE, browser.now()).unwrap();
    assert!((70.0..=100.0).contains(&speed), "{speed}");
    let left = state.transfers.time_left(only(&browser), browser.now());
    assert!((6_000..9_000).contains(&left.unwrap()), "{left:?}");
}

#[test]
fn a_pause_does_not_count_as_slowness() {
    let (mut browser, _) = receiving();
    progress(&mut browser, FILE, 100, TransferState::Running);
    progress(&mut browser, FILE, 100, TransferState::Paused);
    assert_eq!(only(&browser).status, DownloadStatus::Paused);
    browser.advance(60_000);
    progress(&mut browser, FILE, 100, TransferState::Running);
    browser.advance(1_000);
    progress(&mut browser, FILE, 200, TransferState::Running);
    let speed = browser.state().transfers.speed(FILE, browser.now());
    assert!(speed.is_none_or(|speed| speed > 90.0), "{speed:?}");
}

#[test]
fn receiving_a_little_more_is_not_worth_writing_to_the_disk() {
    let (mut browser, _) = receiving();
    let saved = browser.documents().downloads.clone();
    progress(&mut browser, FILE, 400, TransferState::Running);
    assert_eq!(only(&browser).received_bytes, 400);
    assert_eq!(browser.documents().downloads, saved);
    progress(&mut browser, FILE, 1_000, TransferState::Completed);
    let saved = &browser.documents().downloads[0];
    assert_eq!(saved.status, DownloadStatus::Completed);
    assert_eq!(saved.received_bytes, 1_000);
}

#[test]
fn a_finished_file_has_a_date_and_a_size() {
    let mut browser = Browser::new();
    let tab = browser.open("https://files.example/");
    offer(&mut browser, FILE, tab, "report.pdf", "application/pdf");
    answer_listing(&mut browser, &[]).unwrap();
    browser.advance(5_000);
    browser.report(EngineEvent::DownloadProgress {
        download: FILE,
        received_bytes: 640,
        total_bytes: None,
        state: TransferState::Completed,
    });
    let download = only(&browser);
    assert_eq!(download.ended_at, Some(browser.now()));
    assert_eq!(download.total_bytes, Some(640));
    assert!(browser.state().transfers.get(FILE).is_none());
}

#[test]
fn the_user_controls_a_transfer() {
    let (mut browser, _) = receiving();
    browser.take_effects();
    browser.send(DownloadCommand::Resume(FILE));
    assert_eq!(engine_requests(&mut browser), [], "it is not paused");
    browser.send(DownloadCommand::Pause(FILE));
    let requests = engine_requests(&mut browser);
    assert_eq!(requests, [EngineRequest::PauseDownload(FILE)]);
    progress(&mut browser, FILE, 100, TransferState::Paused);
    browser.send(DownloadCommand::Resume(FILE));
    let requests = engine_requests(&mut browser);
    assert_eq!(requests, [EngineRequest::ResumeDownload(FILE)]);
    browser.send(DownloadCommand::Cancel(FILE));
    let requests = engine_requests(&mut browser);
    assert_eq!(requests, [EngineRequest::CancelDownload(FILE)]);
    progress(&mut browser, FILE, 100, TransferState::Cancelled);
    assert_eq!(only(&browser).status, DownloadStatus::Cancelled);
}

#[test]
fn a_cancelled_file_is_no_longer_announced() {
    let (mut browser, _) = receiving();
    let announced = |browser: &Browser| {
        let mut windows = browser.state().windows.values();
        windows.any(|window| !window.toasts.is_empty())
    };
    assert!(announced(&browser), "the start is told");
    browser.send(DownloadCommand::Cancel(FILE));
    progress(&mut browser, FILE, 100, TransferState::Cancelled);
    assert!(!announced(&browser));
}

#[test]
fn starting_again_replaces_the_failed_attempt() {
    let (mut browser, tab) = receiving();
    progress(&mut browser, FILE, 300, TransferState::Interrupted);
    browser.take_effects();
    browser.send(DownloadCommand::Retry(FILE));
    let url = ADDRESS.to_owned();
    assert_eq!(
        engine_requests(&mut browser),
        [EngineRequest::Download { tab, url }]
    );
    let again = DownloadId(901);
    offer(&mut browser, again, tab, "report.pdf", "application/pdf");
    answer_listing(&mut browser, &[]).unwrap();
    assert_eq!(only(&browser).id, again);
}

#[test]
fn a_file_starts_again_without_any_page_left() {
    let (mut browser, tab) = receiving();
    progress(&mut browser, FILE, 300, TransferState::Interrupted);
    // The list of downloads takes the screen, and the site is put to sleep.
    browser.send(LibraryCommand::Open(LibrarySection::Downloads));
    browser.send(TabCommand::Unload(tab));
    assert_eq!(browser.engine().open_pages(), []);
    browser.send(DownloadCommand::Retry(FILE));
    let page = browser.engine().open_pages()[0];
    assert_eq!(browser.engine().page(page).unwrap().url, ADDRESS);
}

#[test]
fn a_transfer_cut_by_the_end_of_the_browser_is_marked_so() {
    let (mut browser, _) = receiving();
    progress(&mut browser, FILE, 300, TransferState::Running);
    let mut browser = browser.relaunch();
    let download = only(&browser);
    assert_eq!(download.status, DownloadStatus::Interrupted);
    assert_eq!(download.ended_at, Some(START));
    assert_eq!(
        browser.documents().downloads[0].status,
        DownloadStatus::Interrupted
    );
    browser.send(DownloadCommand::ClearFinished);
    assert!(browser.state().downloads.is_empty());
}

#[test]
fn an_unknown_transfer_changes_nothing() {
    let mut browser = Browser::with_documents(Documents::default());
    progress(&mut browser, FILE, 10, TransferState::Running);
    assert!(browser.state().downloads.is_empty());
}
