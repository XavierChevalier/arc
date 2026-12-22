//! Writing a bookmark file.

use super::*;
use solstice_application::features::tabs::TabCommand;
use solstice_application::internal_page::SettingsSection;
use solstice_domain::page::Disposition;

fn place(browser: &mut Browser) -> (AskId, String) {
    let requests = browser.take_system_requests();
    let [SystemRequest::ShowDialog { ask, dialog }] = requests.as_slice() else {
        panic!("a dialog opens: {requests:?}");
    };
    let FileDialogKind::Save { file_name } = &dialog.kind else {
        panic!("a place to save is asked: {dialog:?}");
    };
    (*ask, file_name.clone())
}

/// Chooses where to write, and returns what is written.
fn export(browser: &mut Browser) -> (AskId, String) {
    browser.take_effects();
    browser.send(ImportCommand::Export);
    let (ask, name) = place(browser);
    assert_eq!(name, "ExportFileName.html");
    let paths = vec![PathBuf::from("/home/ada/mine.html")];
    browser.system(SystemEvent::FilesChosen { ask, paths });
    match files(browser).as_slice() {
        [FileRequest::Write { ask, path, bytes }] => {
            assert!(path.ends_with("mine.html"));
            (*ask, String::from_utf8(bytes.to_vec()).unwrap())
        }
        other => panic!("one file is written: {other:?}"),
    }
}

#[test]
fn everything_the_user_keeps_can_be_read_back() {
    let mut browser = Browser::new();
    let file = bookmark_file(&[("Bread", &["https://rye.example/", "https://oat.example/"])]);
    import(&mut browser, &file);
    let favourite = browser.open("https://favourite.example/");
    let space = browser.window().space;
    browser.arrange(|state| {
        state.workspace.set_title(favourite, "Favourite").unwrap();
        state.workspace.toggle_favorite(favourite, space).unwrap();
    });
    browser.open("https://passing.example/");

    let (_, written) = export(&mut browser);
    let mut other = Browser::new();
    import(&mut other, &written);
    let expected = "ImportedFolder\n  Home\n    ImportedFolder\n      Bread\n        \
         https://rye.example/\n        https://oat.example/\n  Favourite\n";
    let workspace = &other.state().workspace;
    assert_eq!(outline(workspace, &current(&other).pinned), expected);
}

#[test]
fn a_pinned_tab_is_written_with_the_address_it_returns_to() {
    let mut browser = Browser::new();
    let tab = browser.open("https://home.example/");
    let space = browser.window().space;
    browser.arrange(|state| {
        state.workspace.toggle_pin(tab, space).unwrap();
        let elsewhere = "https://home.example/elsewhere";
        state.workspace.set_url(tab, elsewhere).unwrap();
    });
    let (_, written) = export(&mut browser);
    assert!(written.contains("\"https://home.example/\""));
    assert!(!written.contains("elsewhere"));
}

#[test]
fn pages_of_the_browser_itself_mean_nothing_elsewhere() {
    let mut browser = Browser::new();
    let space = browser.window().space;
    browser.send(TabCommand::Open {
        url: InternalPage::Settings(SettingsSection::About).url(),
        disposition: Disposition::NewTab,
    });
    let tab = browser.active_tab().unwrap();
    browser.arrange(|state| {
        let destination = Destination::Pinned { space, index: 0 };
        state.workspace.move_item(tab, destination).unwrap();
    });
    let (_, written) = export(&mut browser);
    assert!(!written.contains("solstice:"), "{written}");
}

#[test]
fn the_user_is_told_where_the_file_is_or_why_it_is_not() {
    let mut browser = Browser::new();
    let (ask, _) = export(&mut browser);
    let path = PathBuf::from("/home/ada/mine (2).html");
    let written = StorageEvent::FileWritten {
        ask,
        path: path.clone(),
    };
    browser.storage(written);
    let toast = browser.window().toasts.last().unwrap();
    assert_eq!(toast.message, Message::BookmarksExported { path });

    let (ask, _) = export(&mut browser);
    let reason = "the disk is full".to_owned();
    browser.storage(StorageEvent::FileRefused { ask, reason });
    assert!(browser.window().toasts.last().unwrap().message.is_problem());
}
