//! Choosing and reading a file.

use super::*;

#[test]
fn browsers_found_on_this_computer_are_listed() {
    let mut browser = Browser::new();
    browser.take_effects();
    browser.send(ImportCommand::LookForBrowsers);
    assert_eq!(files(&mut browser), [FileRequest::LookForBrowsers]);
    assert_eq!(browser.state().import.sources, None);
    let sources = vec![ImportSource {
        name: "Chromium".into(),
        path: "/home/ada/.config/chromium/Default/Bookmarks".into(),
        format: ImportFormat::ChromiumBookmarks,
        history: None,
    }];
    browser.storage(StorageEvent::BrowsersFound(sources.clone()));
    assert_eq!(browser.state().import.sources, Some(sources));
}

#[test]
fn the_page_that_imports_looks_for_browsers_once() {
    let mut browser = Browser::new();
    browser.take_effects();
    browser.send(SettingsCommand::Open(SettingsSection::Import));
    assert_eq!(files(&mut browser), [FileRequest::LookForBrowsers]);
    assert!(browser.state().import.is_looking);
    browser.open("https://news.example/");
    browser.send(SettingsCommand::Open(SettingsSection::Import));
    browser.storage(StorageEvent::BrowsersFound(Vec::new()));
    browser.advance(60_000);
    assert_eq!(files(&mut browser), []);
    assert!(!browser.state().import.is_looking);
}

#[test]
fn a_file_can_be_chosen_by_hand() {
    let mut browser = Browser::new();
    browser.take_effects();
    browser.send(ImportCommand::ChooseFile);
    let requests = browser.take_system_requests();
    let [SystemRequest::ShowDialog { ask, dialog }] = requests.as_slice() else {
        panic!("a dialog opens: {requests:?}");
    };
    assert_eq!(dialog.kind, FileDialogKind::OpenFile);
    let paths = vec![PathBuf::from("/home/ada/links.html")];
    browser.system(SystemEvent::FilesChosen { ask: *ask, paths });
    assert!(matches!(
        files(&mut browser).as_slice(),
        [FileRequest::Read { path, .. }] if path.ends_with("links.html")
    ));
    assert!(browser.state().import.reading);
}

#[test]
fn closing_the_dialog_changes_nothing() {
    let mut browser = Browser::new();
    browser.take_effects();
    browser.send(ImportCommand::ChooseFile);
    let before = browser.state().import.clone();
    let requests = browser.take_system_requests();
    let [SystemRequest::ShowDialog { ask, .. }] = requests.as_slice() else {
        panic!("a dialog opens: {requests:?}");
    };
    let paths = Vec::new();
    browser.system(SystemEvent::FilesChosen { ask: *ask, paths });
    assert_eq!(browser.state().import, before);
    assert_eq!(files(&mut browser), []);
}

#[test]
fn a_second_choice_waits_for_the_first_to_be_read() {
    let mut browser = Browser::new();
    start_reading(&mut browser);
    browser.send(ImportCommand::From("/home/ada/other.html".into()));
    assert_eq!(files(&mut browser), []);
}

#[test]
fn what_was_read_is_shown_before_anything_is_added() {
    let mut browser = Browser::new();
    let file = bookmark_file(&[("Bread", &["https://rye.example/"])]);
    read(&mut browser, &file);
    let (_, expected) = parse_any_import(&file).unwrap();
    assert_eq!(browser.state().import.ready, Some(expected));
    assert!(!browser.state().import.reading);
    assert_eq!(browser.state().workspace.tab_count(), 0);

    browser.send(ImportCommand::Cancel);
    assert_eq!(browser.state().import.ready, None);
    browser.send(ImportCommand::Confirm);
    assert_eq!(browser.state().workspace.tab_count(), 0);
}

#[test]
fn a_cancelled_file_is_not_shown_when_it_arrives() {
    let mut browser = Browser::new();
    let ask = start_reading(&mut browser);
    browser.send(ImportCommand::Cancel);
    assert!(!browser.state().import.reading);
    let bytes = bookmark_file(&[("Bread", &["https://rye.example/"])]).into_bytes();
    browser.storage(StorageEvent::FileRead { ask, bytes });
    assert_eq!(browser.state().import.ready, None);
}

#[test]
fn a_file_that_cannot_be_used_is_explained_until_the_next_try() {
    let mut browser = Browser::new();
    let ask = start_reading(&mut browser);
    let reason = "no such file".into();
    browser.storage(StorageEvent::FileRefused { ask, reason });
    let problem = |browser: &Browser| browser.state().import.problem;
    assert_eq!(problem(&browser), Some(ImportProblem::Unreadable));

    read(&mut browser, "a letter to a friend");
    let refused = ImportProblem::Refused(ImportError::NotRecognised);
    assert_eq!(problem(&browser), Some(refused));
    assert!(!browser.state().import.reading);

    start_reading(&mut browser);
    assert_eq!(problem(&browser), None);
}

#[test]
fn letters_of_another_encoding_do_not_spoil_the_rest() {
    let mut browser = Browser::new();
    let ask = start_reading(&mut browser);
    let mut bytes = bookmark_file(&[("Bread", &["https://rye.example/"])]).into_bytes();
    let end = bytes.len() - "</DL><p>\n".len();
    let latin = b"<DT><A HREF=\"https://cafe.example/\">Caf\xe9</A>\n";
    bytes.splice(end..end, latin.iter().copied());
    browser.storage(StorageEvent::FileRead { ask, bytes });
    browser.send(ImportCommand::Confirm);
    assert_eq!(browser.state().workspace.tab_count(), 2);
}

#[test]
fn nobody_looks_for_browsers_before_the_page_that_imports_is_on_screen() {
    let mut browser = Browser::new();
    browser.take_effects();
    browser.open("https://news.example/");
    browser.send(SettingsCommand::Open(SettingsSection::General));
    assert_eq!(files(&mut browser), []);
}

fn found(browser: &mut Browser, format: ImportFormat, path: &str, history: Option<&str>) {
    let source = ImportSource {
        name: "Other".into(),
        path: path.into(),
        format,
        history: history.map(Into::into),
    };
    browser.storage(StorageEvent::BrowsersFound(vec![source]));
    browser.take_effects();
    browser.send(ImportCommand::From(path.into()));
}

/// The only database asked for since the last call.
fn database_asked(browser: &mut Browser) -> (AskId, PathBuf) {
    match files(browser).as_slice() {
        [FileRequest::ReadBrowser { ask, path }] => (*ask, path.clone()),
        other => panic!("one database is read: {other:?}"),
    }
}

fn page(url: &str) -> ImportedVisit {
    ImportedVisit {
        url: url.into(),
        title: "News".into(),
        visited_at: START.plus(-DAY),
        visit_count: 2,
    }
}

/// Bookmarks and history are in two files, and make one offer.
fn bookmarks_read(browser: &mut Browser) -> AskId {
    let (bookmarks, history) = ("/home/ada/Bookmarks", "/home/ada/History");
    found(
        browser,
        ImportFormat::ChromiumBookmarks,
        bookmarks,
        Some(history),
    );
    let requests = files(browser);
    let [FileRequest::Read { ask, .. }] = requests.as_slice() else {
        panic!("the bookmarks are read first: {requests:?}");
    };
    let bytes = bookmark_file(&[("Bread", &["https://rye.example/"])]).into_bytes();
    browser.storage(StorageEvent::FileRead { ask: *ask, bytes });
    let (ask, path) = database_asked(browser);
    assert_eq!(path, PathBuf::from(history));
    assert!(browser.state().import.reading);
    assert_eq!(browser.state().import.ready, None);
    ask
}

#[test]
fn the_history_of_a_browser_comes_with_its_bookmarks() {
    let mut browser = Browser::new();
    let ask = bookmarks_read(&mut browser);
    let data = ImportedData {
        history: vec![page("https://news.example/")],
        ..ImportedData::default()
    };
    browser.storage(StorageEvent::BrowserRead { ask, data });
    let import = &browser.state().import;
    let ready = import.ready.as_ref().unwrap();
    assert_eq!((ready.bookmarks.len(), ready.history.len()), (1, 1));
    assert!(!import.reading);
}

#[test]
fn bookmarks_are_offered_when_the_history_cannot_be_read() {
    let mut browser = Browser::new();
    let ask = bookmarks_read(&mut browser);
    let reason = "busy".into();
    browser.storage(StorageEvent::FileRefused { ask, reason });
    let import = &browser.state().import;
    assert_eq!(import.ready.as_ref().unwrap().bookmarks.len(), 1);
    assert_eq!((import.reading, import.problem), (false, None));
    let toast = browser.window().toasts.last().unwrap();
    let expected = Message::Problem(Problem::HistoryLeftBehind);
    assert_eq!(toast.message, expected);
}

#[test]
fn a_cancelled_import_forgets_the_bookmarks_already_read() {
    let mut browser = Browser::new();
    let ask = bookmarks_read(&mut browser);
    browser.send(ImportCommand::Cancel);
    let data = ImportedData::default();
    browser.storage(StorageEvent::BrowserRead { ask, data });
    assert_eq!(browser.state().import.ready, None);
    let place = "/home/ada/places.sqlite";
    found(&mut browser, ImportFormat::FirefoxPlaces, place, None);
    let (ask, _) = database_asked(&mut browser);
    let data = ImportedData {
        history: vec![page("https://news.example/")],
        ..ImportedData::default()
    };
    let expected = Some(data.clone());
    browser.storage(StorageEvent::BrowserRead { ask, data });
    assert_eq!(browser.state().import.ready, expected);
}

#[test]
fn a_database_that_cannot_be_read_is_explained() {
    let mut browser = Browser::new();
    let place = "/home/ada/places.sqlite";
    found(&mut browser, ImportFormat::FirefoxPlaces, place, None);
    let (ask, path) = database_asked(&mut browser);
    assert_eq!(path, PathBuf::from(place));
    let reason = "busy".into();
    browser.storage(StorageEvent::FileRefused { ask, reason });
    let import = &browser.state().import;
    assert_eq!(import.problem, Some(ImportProblem::Unreadable));
    assert_eq!((import.reading, &import.ready), (false, &None));
}

#[test]
fn a_history_alone_is_brought_and_announced() {
    let mut browser = Browser::new();
    let place = "/home/ada/History";
    found(&mut browser, ImportFormat::ChromiumHistory, place, None);
    let (ask, _) = database_asked(&mut browser);
    let tomorrow = ImportedVisit {
        visited_at: START.plus(DAY),
        ..page("https://later.example/")
    };
    let data = ImportedData {
        history: vec![tomorrow, page("https://news.example/")],
        ..ImportedData::default()
    };
    browser.storage(StorageEvent::BrowserRead { ask, data });
    browser.take_effects();
    browser.send(ImportCommand::Confirm);
    let effects = browser.take_effects();
    let brought = effects.iter().find_map(|effect| match effect {
        Effect::History(HistoryRequest::Import { visits, .. }) => Some(visits),
        _ => None,
    });
    // A clock that was wrong does not keep a page on top for years.
    let dates: Vec<_> = brought.unwrap().iter().map(|it| it.visited_at).collect();
    assert_eq!(dates, [START, START.plus(-DAY)]);
    let toast = browser.window().toasts.last().unwrap();
    assert_eq!(toast.message, Message::HistoryImported { pages: 2 });
}
