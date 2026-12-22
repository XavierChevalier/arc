//! Folders, and live folders kept in step with a feed.

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    reason = "a helper that fails fails its test"
)]

mod deleting;
mod following;
mod ordinary;
mod refreshing;

use solstice_application::Command;
use solstice_application::features::command_bar::CommandBarCommand;
use solstice_application::features::folders::{FeedEditor, FeedProblem, FolderCommand};
use solstice_application::features::sidebar::{Renaming, SidebarCommand};
use solstice_application::features::tabs::TabCommand;
use solstice_application::features::toasts::{Message, Problem};
use solstice_application::features::windows::WindowCommand;
use solstice_application::ports::system::{AskId, FetchError, FetchRequest, Fetched};
use solstice_application::state::{Overlay, Question};
use solstice_domain::ids::{FolderId, ItemId, TabId};
use solstice_domain::workspace::{Destination, Folder, FolderContent, MAX_FOLDER_DEPTH, Space};
use solstice_testkit::browser::Browser;
use std::fmt::Write as _;

fn current(browser: &Browser) -> &Space {
    let space = browser.window().space;
    browser.state().workspace.space(space).unwrap()
}

fn folder(browser: &Browser, id: FolderId) -> &Folder {
    browser.state().workspace.folder(id).unwrap()
}

/// The first pinned item, which is a folder.
fn top_folder(browser: &Browser) -> FolderId {
    match current(browser).pinned.first() {
        Some(ItemId::Folder(folder)) => *folder,
        other => panic!("a folder is pinned: {other:?}"),
    }
}

/// A folder holding this many tabs, top to bottom in the order they are returned.
fn folder_of(browser: &mut Browser, tabs: usize) -> (FolderId, Vec<TabId>) {
    let opened: Vec<TabId> = (0..tabs)
        .map(|index| browser.open(&format!("https://site{index}.example/")))
        .collect();
    let space = browser.window().space;
    browser.send(FolderCommand::Create { space });
    browser.send(SidebarCommand::StopRenaming);
    let folder = top_folder(browser);
    browser.arrange(|state| {
        for tab in &opened {
            let index = usize::MAX;
            let destination = Destination::Folder { folder, index };
            state.workspace.move_item(*tab, destination).unwrap();
        }
    });
    (folder, opened)
}

/// A feed with these entries, by the end of their address.
fn feed(title: &str, entries: &[&str]) -> Vec<u8> {
    let mut items = String::new();
    for entry in entries {
        let link = format!("https://news.example/{entry}");
        write!(
            items,
            "<item><title>{entry}</title><link>{link}</link></item>"
        )
        .unwrap();
    }
    format!("<rss version=\"2.0\"><channel><title>{title}</title>{items}</channel></rss>")
        .into_bytes()
}

fn fetches(browser: &mut Browser) -> Vec<(AskId, FetchRequest)> {
    use solstice_application::effect::SystemRequest;
    let requests = browser.take_system_requests().into_iter();
    requests
        .filter_map(|request| match request {
            SystemRequest::Fetch { ask, request } => Some((ask, request)),
            _ => None,
        })
        .collect()
}

fn only_fetch(browser: &mut Browser) -> (AskId, FetchRequest) {
    let mut found = fetches(browser);
    assert_eq!(found.len(), 1, "{found:?}");
    found.remove(0)
}

fn answer(browser: &mut Browser, ask: AskId, result: Result<Fetched, FetchError>) {
    use solstice_application::ports::system::SystemEvent;
    browser.system(SystemEvent::Fetched { ask, result });
}

/// What a server sends from an address.
#[expect(clippy::unnecessary_wraps, reason = "what `answer` takes")]
fn page(url: &str, bytes: Vec<u8>) -> Result<Fetched, FetchError> {
    Ok(Fetched {
        url: url.into(),
        mime_type: String::new(),
        bytes,
    })
}

const FEED: &str = "https://news.example/feed";

/// Types an address in the editor of live folders; returns what was asked to the network.
fn submit(browser: &mut Browser, url: &str) -> (AskId, FetchRequest) {
    browser.take_effects();
    browser.send(FolderCommand::EditFeed(None));
    browser.send(FolderCommand::SaveFeed { url: url.into() });
    only_fetch(browser)
}

/// A live folder that has just received these entries.
fn live_folder(browser: &mut Browser, entries: &[&str]) -> FolderId {
    let (ask, _) = submit(browser, FEED);
    answer(browser, ask, page(FEED, feed("The News", entries)));
    top_folder(browser)
}

fn titles(browser: &Browser, id: FolderId) -> Vec<&str> {
    let workspace = &browser.state().workspace;
    let tabs = workspace.tabs_in(id).into_iter();
    tabs.map(|tab| workspace.tab(tab).unwrap().title.as_str())
        .collect()
}
