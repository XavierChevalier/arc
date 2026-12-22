//! What the user hears about their files, and does with them.

use super::*;

#[test]
fn an_ordinary_file_opens_at_once() {
    let mut browser = finished();
    browser.send(DownloadCommand::Open(FILE));
    let path = PathBuf::from("/home/ada/Downloads/report.pdf");
    assert_eq!(
        browser.take_system_requests(),
        [SystemRequest::OpenFile(path.clone())]
    );
    browser.send(DownloadCommand::Reveal(FILE));
    assert_eq!(
        browser.take_system_requests(),
        [SystemRequest::RevealFile(path)]
    );
}

#[test]
fn a_file_that_can_run_code_opens_after_a_confirmation() {
    let mut browser = finished();
    browser.arrange(|state| state.downloads[0].dangerous = true);
    browser.send(DownloadCommand::Open(FILE));
    assert!(browser.take_system_requests().is_empty());
    let Some(Overlay::Confirm(confirmation)) = &browser.window().overlay else {
        panic!("a confirmation");
    };
    let file_name = "report.pdf".to_owned();
    assert_eq!(
        confirmation.question,
        Question::OpenDangerousFile { file_name }
    );
    browser.send(Command::Confirm(true));
    let path = "/home/ada/Downloads/report.pdf".into();
    assert_eq!(
        browser.take_system_requests(),
        [SystemRequest::OpenFile(path)]
    );
}

#[test]
fn a_file_that_is_still_coming_does_not_open() {
    let (mut browser, _) = receiving();
    browser.take_effects();
    browser.send(DownloadCommand::Open(FILE));
    browser.send(DownloadCommand::Reveal(FILE));
    assert!(browser.take_system_requests().is_empty());
}

#[test]
fn clearing_the_list_keeps_what_is_still_coming() {
    let mut browser = finished();
    let tab = browser.active_tab().unwrap();
    let coming = DownloadId(901);
    offer(&mut browser, coming, tab, "film.mp4", "video/mp4");
    answer_listing(&mut browser, &[]).unwrap();
    browser.send(DownloadCommand::ClearFinished);
    assert_eq!(only(&browser).id, coming);
    browser.take_effects();
    browser.send(DownloadCommand::Remove(coming));
    assert!(browser.state().downloads.is_empty());
    let requests = engine_requests(&mut browser);
    assert_eq!(requests, [EngineRequest::CancelDownload(coming)]);
}

#[test]
fn the_user_hears_about_the_start_then_the_end() {
    let (mut browser, _) = receiving();
    let file_name = "report.pdf".to_owned();
    let started = Message::DownloadStarted {
        file_name: file_name.clone(),
    };
    assert_eq!(messages(&browser), [started]);
    progress(&mut browser, FILE, 1_000, TransferState::Completed);
    let finished = Message::DownloadFinished { file_name };
    assert_eq!(messages(&browser), [finished], "one replaces the other");
    let toast = browser.window().toasts[0].clone();
    assert!(matches!(toast.offer, Some((Offer::Open, _))));
    browser.take_effects();
    browser.send(ToastCommand::Act(toast.id));
    let requests = browser.take_system_requests();
    assert!(matches!(requests.as_slice(), [SystemRequest::OpenFile(_)]));
}

#[test]
fn a_failure_offers_to_try_again() {
    let (mut browser, _) = receiving();
    progress(&mut browser, FILE, 300, TransferState::Interrupted);
    let toast = &browser.window().toasts[0];
    let file_name = "report.pdf".to_owned();
    assert_eq!(toast.message, Message::DownloadFailed { file_name });
    assert!(matches!(toast.offer, Some((Offer::Retry, _))));
}

#[test]
fn a_user_looking_elsewhere_gets_a_notification_that_leads_to_the_file() {
    let (mut browser, _) = receiving();
    leave_the_browser(&mut browser);
    progress(&mut browser, FILE, 1_000, TransferState::Completed);
    let requests = browser.take_system_requests();
    let [SystemRequest::Notify { ask, notification }] = requests.as_slice() else {
        panic!("{requests:?}");
    };
    assert_eq!(notification.title, "DownloadFinished");
    assert_eq!(notification.body, "report.pdf");
    browser.system(SystemEvent::NotificationClicked(*ask));
    assert!(browser.window().focused);
    let shown = browser
        .active_tab()
        .and_then(|tab| browser.state().internal_page(tab));
    assert_eq!(
        shown,
        Some(InternalPage::Library(LibrarySection::Downloads))
    );
}

#[test]
fn a_user_in_front_of_the_browser_gets_no_notification() {
    let mut browser = receiving().0;
    browser.take_effects();
    progress(&mut browser, FILE, 1_000, TransferState::Completed);
    assert!(browser.take_system_requests().is_empty());
}

#[test]
fn the_name_of_a_file_already_received_is_free_once_the_file_is_gone() {
    let mut browser = finished();
    let tab = browser.active_tab().unwrap();
    offer(
        &mut browser,
        DownloadId(901),
        tab,
        "report.pdf",
        "application/pdf",
    );
    answer_listing(&mut browser, &[]).unwrap();
    let path = accepted(&mut browser).unwrap();
    assert_eq!(path, Path::new("/home/ada/Downloads/report.pdf"));
}

#[test]
fn a_file_of_another_day_is_never_asked_again_from_a_private_page() {
    let mut browser = Browser::new();
    let public = browser.open("https://news.example/");
    let known = finished().state().downloads[0].clone();
    browser.arrange(|state| {
        state.downloads.push(Download {
            status: DownloadStatus::Interrupted,
            ..known
        });
    });
    browser.send(WindowCommand::NewPrivate);
    browser.open("https://secret.example/");
    browser.take_effects();
    browser.send(DownloadCommand::Retry(FILE));
    let url = ADDRESS.into();
    let again = EngineRequest::Download { tab: public, url };
    assert_eq!(engine_requests(&mut browser), [again]);
}

#[test]
fn a_file_taken_off_the_list_leaves_no_measure_behind() {
    let (mut browser, _) = receiving();
    progress(&mut browser, FILE, 300, TransferState::Running);
    assert!(browser.state().transfers.get(FILE).is_some());
    browser.send(DownloadCommand::Remove(FILE));
    assert!(browser.state().transfers.get(FILE).is_none());
}

/// The disk keeps the previous copy of every document, in case the present one is damaged.
#[test]
fn a_file_taken_off_the_list_also_leaves_the_previous_copy() {
    for erasure in [
        DownloadCommand::Remove(FILE),
        DownloadCommand::ClearFinished,
    ] {
        let mut browser = finished();
        browser.take_effects();
        browser.send(erasure);
        assert!(browser.documents().downloads.is_empty());
        assert_eq!(
            browser.take_effects().last(),
            Some(&Effect::ForgetPrevious(DocumentKey::Downloads))
        );
    }
}
