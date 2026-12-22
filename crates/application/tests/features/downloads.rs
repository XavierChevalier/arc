//! Files coming from the web: where they go, how they progress, what the user hears about them.

#![expect(
    clippy::unwrap_used,
    reason = "a test that goes wrong should stop at once"
)]

mod list;
mod private;
mod progress;

use proptest::prelude::*;
use solstice_application::command::Command;
use solstice_application::effect::{Effect, FileRequest, SystemRequest};
use solstice_application::event::{StorageEvent, WindowEvent};
use solstice_application::features::downloads::DownloadCommand;
use solstice_application::features::library::LibraryCommand;
use solstice_application::features::prompts::{Answer, PageQuestion, PromptCommand};
use solstice_application::features::tabs::TabCommand;
use solstice_application::features::toasts::{Message, Offer, ToastCommand};
use solstice_application::features::windows::WindowCommand;
use solstice_application::internal_page::{InternalPage, LibrarySection};
use solstice_application::ports::engine::{EngineEvent, EngineRequest, TransferState};
use solstice_application::ports::storage::DocumentKey;
use solstice_application::ports::system::{AskId, FileDialogKind, SystemEvent};
use solstice_application::state::{Overlay, Question};
use solstice_application::{Documents, Event};
use solstice_domain::ids::{DownloadId, TabId};
use solstice_domain::library::{Danger, Download, DownloadStatus};
use solstice_testkit::browser::{Browser, START};
use std::path::{Path, PathBuf};

const FILE: DownloadId = DownloadId(900);
const ADDRESS: &str = "https://files.example/get?id=7";

fn offer(browser: &mut Browser, download: DownloadId, tab: TabId, name: &str, mime_type: &str) {
    browser.report(EngineEvent::DownloadOffered {
        download,
        tab,
        url: ADDRESS.into(),
        file_name: name.into(),
        mime_type: mime_type.into(),
        total_bytes: Some(1_000),
    });
}

fn progress(browser: &mut Browser, download: DownloadId, received: u64, state: TransferState) {
    browser.report(EngineEvent::DownloadProgress {
        download,
        received_bytes: received,
        total_bytes: Some(1_000),
        state,
    });
}

/// Answers the question about what the directory of downloads holds, if it was asked.
fn answer_listing(browser: &mut Browser, names: &[&str]) -> Option<PathBuf> {
    let (ask, path) = browser.take_effects().into_iter().find_map(listing)?;
    browser.storage(StorageEvent::DirectoryListed {
        ask,
        names: names.iter().map(ToString::to_string).collect(),
    });
    Some(path)
}

fn listing(effect: Effect) -> Option<(AskId, PathBuf)> {
    match effect {
        Effect::File(FileRequest::ListDirectory { ask, path }) => Some((ask, path)),
        _ => None,
    }
}

fn engine_requests(browser: &mut Browser) -> Vec<EngineRequest> {
    let effects = browser.take_effects().into_iter();
    effects
        .filter_map(|effect| match effect {
            Effect::Engine(request) => Some(request),
            _ => None,
        })
        .collect()
}

fn accepted(browser: &mut Browser) -> Option<PathBuf> {
    engine_requests(browser)
        .into_iter()
        .find_map(|request| match request {
            EngineRequest::AcceptDownload { path, .. } => Some(path),
            _ => None,
        })
}

/// A browser that is receiving `report.pdf`.
fn receiving() -> (Browser, TabId) {
    let mut browser = Browser::new();
    let tab = browser.open("https://files.example/");
    offer(&mut browser, FILE, tab, "report.pdf", "application/pdf");
    answer_listing(&mut browser, &[]).unwrap();
    (browser, tab)
}

fn finished() -> Browser {
    let (mut browser, _) = receiving();
    progress(&mut browser, FILE, 1_000, TransferState::Completed);
    browser.take_effects();
    browser
}

fn only(browser: &Browser) -> &Download {
    let downloads = &browser.state().downloads;
    assert_eq!(downloads.len(), 1, "{downloads:?}");
    &downloads[0]
}

fn messages(browser: &Browser) -> Vec<Message> {
    let toasts = browser.window().toasts.iter();
    toasts.map(|toast| toast.message.clone()).collect()
}

#[test]
fn a_file_goes_to_the_directory_of_downloads() {
    let mut browser = Browser::new();
    let tab = browser.open("https://files.example/");
    offer(&mut browser, FILE, tab, "report.pdf", "application/pdf");
    let listed = answer_listing(&mut browser, &["other.pdf"]).unwrap();
    assert_eq!(listed, Path::new("/home/ada/Downloads"));
    assert_eq!(
        accepted(&mut browser).unwrap(),
        Path::new("/home/ada/Downloads/report.pdf")
    );
    let download = only(&browser);
    assert_eq!(download.status, DownloadStatus::InProgress);
    assert_eq!(download.started_at, START);
    assert!(!download.dangerous);
}

#[test]
fn a_file_goes_to_the_directory_the_user_chose() {
    let mut browser = Browser::new();
    browser.arrange(|state| state.settings.download_directory = Some("/data/inbox".into()));
    let tab = browser.open("https://files.example/");
    offer(&mut browser, FILE, tab, "a.png", "image/png");
    let listed = answer_listing(&mut browser, &[]).unwrap();
    assert_eq!(listed, Path::new("/data/inbox"));
    assert_eq!(only(&browser).path, Path::new("/data/inbox/a.png"));
}

#[test]
fn a_file_never_replaces_one_that_is_already_there() {
    let mut browser = Browser::new();
    let tab = browser.open("https://files.example/");
    offer(&mut browser, FILE, tab, "report.pdf", "application/pdf");
    answer_listing(&mut browser, &["Report.PDF", "report (2).pdf"]).unwrap();
    assert_eq!(only(&browser).file_name, "report (3).pdf");
}

#[test]
fn two_files_with_the_same_name_arriving_together_stay_apart() {
    let (mut browser, tab) = receiving();
    offer(
        &mut browser,
        DownloadId(901),
        tab,
        "report.pdf",
        "application/pdf",
    );
    // The first one is not on the disk under its name yet.
    answer_listing(&mut browser, &[]).unwrap();
    let names: Vec<_> = browser
        .state()
        .downloads
        .iter()
        .map(|d| &d.file_name)
        .collect();
    assert_eq!(
        names,
        ["report (2).pdf", "report.pdf"],
        "the latest comes first"
    );
}

proptest! {
    #[test]
    fn whatever_a_server_calls_a_file_it_stays_in_the_directory(name in ".{0,40}") {
        let mut browser = Browser::new();
        let tab = browser.open("https://files.example/");
        offer(&mut browser, FILE, tab, &name, "text/plain");
        let prompt = browser.state().prompt_for(tab).map(|prompt| prompt.id);
        if let Some(prompt) = prompt {
            browser.send(PromptCommand { prompt, answer: Answer::Accept });
        }
        answer_listing(&mut browser, &[]).unwrap();
        let path = accepted(&mut browser).unwrap();
        prop_assert_eq!(path.parent(), Some(Path::new("/home/ada/Downloads")));
        prop_assert!(path.file_name().is_some());
    }
}

#[test]
fn the_user_may_choose_the_place_of_each_file() {
    let mut browser = Browser::new();
    browser.arrange(|state| state.settings.ask_where_to_save = true);
    let tab = browser.open("https://files.example/");
    browser.take_effects();
    offer(&mut browser, FILE, tab, "report.pdf", "application/pdf");
    let requests = browser.take_system_requests();
    let [SystemRequest::ShowDialog { ask, dialog }] = requests.as_slice() else {
        panic!("{requests:?}");
    };
    let file_name = "report.pdf".into();
    assert_eq!(dialog.kind, FileDialogKind::Save { file_name });
    assert_eq!(dialog.directory, Some("/home/ada/Downloads".into()));
    let paths = vec!["/home/ada/taxes/2025.pdf".into()];
    browser.system(SystemEvent::FilesChosen { ask: *ask, paths });
    let download = only(&browser);
    assert_eq!(download.path, Path::new("/home/ada/taxes/2025.pdf"));
    assert_eq!(download.file_name, "2025.pdf");
}

#[test]
fn closing_the_dialog_gives_the_file_up() {
    let mut browser = Browser::new();
    browser.arrange(|state| state.settings.ask_where_to_save = true);
    let tab = browser.open("https://files.example/");
    browser.take_effects();
    offer(&mut browser, FILE, tab, "report.pdf", "application/pdf");
    let requests = browser.take_system_requests();
    let [SystemRequest::ShowDialog { ask, .. }] = requests.as_slice() else {
        panic!("{requests:?}");
    };
    let paths = Vec::new();
    browser.system(SystemEvent::FilesChosen { ask: *ask, paths });
    assert_eq!(
        engine_requests(&mut browser),
        [EngineRequest::CancelDownload(FILE)]
    );
    assert!(browser.state().downloads.is_empty());
}

#[test]
fn a_file_that_can_run_code_waits_for_the_agreement_of_the_user() {
    let mut browser = Browser::new();
    let tab = browser.open("https://files.example/");
    browser.take_effects();
    offer(&mut browser, FILE, tab, "setup.sh", "text/x-sh");
    assert!(answer_listing(&mut browser, &[]).is_none());
    let prompt = browser.state().prompt_for(tab).unwrap().clone();
    let file_name = "setup.sh".to_owned();
    assert_eq!(
        prompt.question,
        PageQuestion::DangerousDownload {
            download: FILE,
            file_name
        }
    );
    let danger = browser.state().transfers.get(FILE).unwrap().danger;
    assert_eq!(danger, Some(Danger::Script), "the question can say why");
    browser.send(PromptCommand {
        prompt: prompt.id,
        answer: Answer::Accept,
    });
    answer_listing(&mut browser, &[]).unwrap();
    assert!(only(&browser).dangerous);
}

#[test]
fn a_file_remembers_where_it_comes_from_wherever_its_page_goes() {
    let mut browser = Browser::new();
    let tab = browser.open("https://files.example/");
    browser.load(tab, "https://bank.example/", "");
    offer(&mut browser, FILE, tab, "setup.sh", "text/x-sh");
    let transfer = browser.state().transfers.get(FILE).unwrap();
    assert_eq!(transfer.source, ADDRESS);
}

#[test]
fn a_file_offered_by_a_page_that_is_gone_is_refused() {
    let mut browser = Browser::new();
    browser.send(WindowCommand::NewPrivate);
    let tab = browser.open("https://files.example/");
    browser.send(WindowCommand::Close);
    browser.take_effects();
    offer(&mut browser, FILE, tab, "gift.pdf", "application/pdf");
    let refused = [EngineRequest::CancelDownload(FILE)];
    assert_eq!(engine_requests(&mut browser), refused);
    assert!(browser.state().transfers.get(FILE).is_none());
}

#[test]
fn a_file_the_user_names_like_a_program_is_opened_like_one() {
    let mut browser = Browser::new();
    browser.arrange(|state| state.settings.ask_where_to_save = true);
    let tab = browser.open("https://files.example/");
    browser.take_effects();
    offer(&mut browser, FILE, tab, "notes.txt", "text/plain");
    let requests = browser.take_system_requests();
    let [SystemRequest::ShowDialog { ask, .. }] = requests.as_slice() else {
        panic!("{requests:?}");
    };
    browser.system(SystemEvent::FilesChosen {
        ask: *ask,
        paths: vec!["/home/ada/run.sh".into()],
    });
    assert!(only(&browser).dangerous);
}

#[test]
fn a_refused_file_leaves_no_trace() {
    let mut browser = Browser::new();
    let tab = browser.open("https://files.example/");
    offer(&mut browser, FILE, tab, "setup.sh", "text/x-sh");
    let prompt = browser.state().prompt_for(tab).unwrap().id;
    browser.take_effects();
    browser.send(PromptCommand {
        prompt,
        answer: Answer::Refuse,
    });
    assert_eq!(
        engine_requests(&mut browser),
        [EngineRequest::CancelDownload(FILE)]
    );
    progress(&mut browser, FILE, 0, TransferState::Cancelled);
    assert!(browser.state().downloads.is_empty());
    assert!(browser.state().transfers.get(FILE).is_none());
}

#[test]
fn an_offer_taken_back_during_the_dialog_is_forgotten() {
    let mut browser = Browser::new();
    let tab = browser.open("https://files.example/");
    offer(&mut browser, FILE, tab, "report.pdf", "application/pdf");
    progress(&mut browser, FILE, 0, TransferState::Cancelled);
    answer_listing(&mut browser, &[]).unwrap();
    assert!(accepted(&mut browser).is_none());
    assert!(browser.state().downloads.is_empty());
}

fn leave_the_browser(browser: &mut Browser) {
    for window in browser.state().focus_order.clone() {
        browser.handle(Event::Window(window, WindowEvent::Focused(false)));
    }
    browser.take_effects();
}
