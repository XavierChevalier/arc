//! Bringing data from another browser, writing it for another one, and the first launch.

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    reason = "a helper that fails fails its test"
)]

mod choosing;
mod confirming;
mod exporting;
mod welcome;

use proptest::prelude::*;
use solstice_application::effect::{FileRequest, HistoryRequest, SystemRequest};
use solstice_application::event::StorageEvent;
use solstice_application::features::import::{
    ImportCommand, ImportProblem, ImportSource, WelcomeCommand, WelcomeStep,
};
use solstice_application::features::settings::SettingsCommand;
use solstice_application::features::spaces::SpaceCommand;
use solstice_application::features::tabs::TabCommand;
use solstice_application::features::toasts::{Message, Problem};
use solstice_application::features::windows::WindowCommand;
use solstice_application::internal_page::{InternalPage, SettingsSection};
use solstice_application::ports::system::{AskId, FileDialogKind, SystemEvent};
use solstice_application::state::Window;
use solstice_application::{Documents, Effect};
use solstice_domain::ids::{FolderId, ItemId, TabId};
use solstice_domain::importing::{
    ImportError, ImportFormat, ImportedData, ImportedVisit, MAX_IMPORT_BYTES, parse_any_import,
};
use solstice_domain::time::DAY;
use solstice_domain::workspace::{
    Destination, Folder, MAX_FAVORITES, MAX_FOLDER_DEPTH, Space, Workspace,
};
use solstice_testkit::browser::{Browser, START, boot_with};
use std::fmt::Write as _;
use std::path::PathBuf;

/// `[("Bread", ["https://…"])]` as the bookmark file any browser writes.
fn bookmark_file(folders: &[(&str, &[&str])]) -> String {
    let mut html = String::from("<!DOCTYPE NETSCAPE-Bookmark-file-1>\n<DL><p>\n");
    for (name, links) in folders {
        write!(html, "<DT><H3>{name}</H3>\n<DL><p>\n").unwrap();
        for link in *links {
            writeln!(html, "<DT><A HREF=\"{link}\">{link}</A>").unwrap();
        }
        html.push_str("</DL><p>\n");
    }
    html.push_str("</DL><p>\n");
    html
}

/// A sidebar file with these spaces, each with one pinned tab, and shared tiles.
fn sidebar_file(spaces: &[&str], tiles: usize) -> String {
    let mut items = Vec::new();
    let mut lists = Vec::new();
    for (index, name) in spaces.iter().enumerate() {
        items.push(format!(
            r#"{{"id":"list{index}","childrenIds":["tab{index}"]}},
               {{"id":"tab{index}","parentID":"list{index}","title":"Tab of {name}",
                 "data":{{"tab":{{"savedURL":"https://space{index}.example/"}}}}}}"#
        ));
        lists.push(format!(
            r#"{{"id":"space{index}","title":"{name}","containerIDs":["pinned","list{index}"]}}"#
        ));
    }
    for tile in 0..tiles {
        items.push(format!(
            r#"{{"id":"tile{tile}","parentID":"tiles",
                 "data":{{"tab":{{"savedURL":"https://tile{tile}.example/"}}}}}}"#
        ));
    }
    format!(
        r#"{{"sidebar":{{"containers":[{{"spaces":[{}],"items":[{}],
            "topAppsContainerIDs":["tiles"]}}]}}}}"#,
        lists.join(","),
        items.join(",")
    )
}

fn files(browser: &mut Browser) -> Vec<FileRequest> {
    let effects = browser.take_effects().into_iter();
    effects
        .filter_map(|effect| match effect {
            Effect::File(request) => Some(request),
            _ => None,
        })
        .collect()
}

/// Asks to read a file; returns what the disk has to answer.
fn start_reading(browser: &mut Browser) -> AskId {
    let path = PathBuf::from("/home/ada/bookmarks.html");
    browser.take_effects();
    browser.send(ImportCommand::From(path.clone()));
    match files(browser).as_slice() {
        [
            FileRequest::Read {
                ask,
                path: read,
                limit,
            },
        ] => {
            assert_eq!((read, *limit), (&path, MAX_IMPORT_BYTES));
            *ask
        }
        other => panic!("one file is read: {other:?}"),
    }
}

fn read(browser: &mut Browser, content: &str) {
    let ask = start_reading(browser);
    let bytes = content.as_bytes().to_vec();
    browser.storage(StorageEvent::FileRead { ask, bytes });
}

fn import(browser: &mut Browser, content: &str) {
    read(browser, content);
    browser.send(ImportCommand::Confirm);
}

fn current(browser: &Browser) -> &Space {
    let space = browser.window().space;
    browser.state().workspace.space(space).unwrap()
}

fn only_folder(browser: &Browser) -> &Folder {
    let Some(ItemId::Folder(folder)) = current(browser).pinned.first() else {
        panic!("a folder is pinned: {:?}", current(browser).pinned);
    };
    browser.state().workspace.folder(*folder).unwrap()
}

/// The folder and its content, as an indented list.
fn outline(workspace: &Workspace, items: &[ItemId]) -> String {
    fn write_items(workspace: &Workspace, items: &[ItemId], depth: usize, text: &mut String) {
        for item in items {
            let title = workspace.display_title(*item).unwrap();
            writeln!(text, "{}{title}", "  ".repeat(depth)).unwrap();
            if let ItemId::Folder(folder) = item {
                let children = &workspace.folder(*folder).unwrap().children;
                write_items(workspace, children, depth + 1, text);
            }
        }
    }
    let mut text = String::new();
    write_items(workspace, items, 0, &mut text);
    text
}
