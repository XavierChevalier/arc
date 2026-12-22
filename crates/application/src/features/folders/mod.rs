//! Folders, and live folders kept in step with a feed.

mod feed_editor;
mod live;

use crate::core::Context;
use crate::features::sidebar::{self, Renaming};
use crate::ports::vocabulary::Text;
use crate::reply::Reply;
use crate::state::Question;
use solstice_domain::ids::{FolderId, ItemId, SpaceId};
use solstice_domain::time::Timestamp;
use solstice_domain::workspace::{Destination, FolderContent, Section, WorkspaceError};

#[derive(Clone, Debug, PartialEq)]
pub enum FolderCommand {
    /// An empty folder at the top of the pinned items, its name being typed.
    Create {
        space: SpaceId,
    },
    /// A folder around some items.
    Wrap(Vec<ItemId>),
    Toggle(FolderId),
    SetIcon {
        folder: FolderId,
        icon: Option<String>,
    },
    /// Asks for confirmation when several tabs would go away.
    Delete {
        folder: FolderId,
        content: FolderContent,
    },
    /// The user agreed.
    DeleteConfirmed {
        folder: FolderId,
        content: FolderContent,
    },
    /// Opens the editor of live folders, for a new one or an existing folder.
    EditFeed(Option<FolderId>),
    /// Changes the address in the editor.
    DraftFeed(String),
    /// Follows the address typed, or one of the feeds a web page announces.
    SaveFeed {
        url: String,
    },
    CancelFeed,
    /// The folder becomes an ordinary one and keeps its tabs.
    StopFeed(FolderId),
    RefreshFeed(FolderId),
}

/// The editor of live folders.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FeedEditor {
    /// `None` while creating.
    pub folder: Option<FolderId>,
    pub url: String,
    pub checking: bool,
    /// Feeds announced by the page, when the address leads to a web page: title and address.
    pub found: Vec<(String, String)>,
    pub problem: Option<FeedProblem>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FeedProblem {
    NotAnAddress,
    Unreachable,
    NotAFeed,
}

/// What is known about the last refresh of a live folder.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FeedStatus {
    pub refreshed_at: Option<Timestamp>,
    pub refreshing: bool,
    pub problem: Option<FeedProblem>,
}

/// The last time a feed was asked for, and how many times in a row it failed since.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Attempt {
    at: Timestamp,
    failures: u32,
}

pub(crate) fn handle(ctx: &mut Context<'_>, command: FolderCommand) {
    match command {
        FolderCommand::Create { space } => create(ctx, space),
        FolderCommand::Wrap(items) => wrap(ctx, &items),
        FolderCommand::Toggle(folder) => toggle(ctx, folder),
        FolderCommand::SetIcon { folder, icon } => {
            // The folder may have left since the menu opened.
            let _ = ctx.workspace_mut().set_folder_icon(folder, icon);
        }
        FolderCommand::Delete { folder, content } => ask_to_delete(ctx, folder, content),
        FolderCommand::DeleteConfirmed { folder, content } => delete(ctx, folder, content),
        FolderCommand::EditFeed(folder) => feed_editor::open(ctx, folder),
        FolderCommand::DraftFeed(text) => feed_editor::change(ctx, text),
        FolderCommand::SaveFeed { url } => feed_editor::submit(ctx, &url),
        FolderCommand::CancelFeed => feed_editor::cancel(ctx),
        FolderCommand::StopFeed(folder) => live::stop(ctx, folder),
        FolderCommand::RefreshFeed(folder) => live::refresh(ctx, folder),
    }
}

pub(crate) fn on_reply(ctx: &mut Context<'_>, folder: FolderId, reply: Reply) {
    if let Reply::Fetched(result) = reply {
        live::receive(ctx, folder, result);
    }
}

pub(crate) fn on_draft_reply(ctx: &mut Context<'_>, reply: Reply) {
    if let Reply::Fetched(result) = reply {
        feed_editor::receive(ctx, result);
    }
}

pub(crate) fn tick(ctx: &mut Context<'_>) {
    live::refresh_due(ctx);
}

fn create(ctx: &mut Context<'_>, space: SpaceId) {
    let name = ctx.text(&Text::NewFolder);
    let (workspace, ids) = ctx.workspace_and_ids();
    let created = workspace.create_folder(ids, &name, Destination::Pinned { space, index: 0 });
    finish_creating(ctx, created);
}

/// The new folder reads in the order of the sidebar, whatever the order of the selection.
fn wrap(ctx: &mut Context<'_>, items: &[ItemId]) {
    let name = ctx.text(&Text::NewFolder);
    let Some(space) = ctx.window().map(|window| window.space) else {
        return;
    };
    let order = ctx.workspace().items_of(space);
    let place = |item: &ItemId| order.iter().position(|other| other == item);
    let mut items = items.to_vec();
    // Favourites belong to no space in particular.
    items.sort_by_key(|item| place(item).unwrap_or(usize::MAX));
    let (workspace, ids) = ctx.workspace_and_ids();
    if let Some(first) = items.first().copied()
        && let Some(Section::Favorites) = workspace.locate(first).map(|it| it.section)
    {
        // There is no folder among them: this one opens in the space on screen.
        let index = usize::MAX;
        let _ = workspace.move_item(first, Destination::Pinned { space, index });
    }
    let created = workspace.wrap_in_folder(ids, &name, &items);
    if let Some(window) = ctx.window_mut().filter(|_| created.is_ok()) {
        window.sidebar.clear_selection();
    }
    finish_creating(ctx, created);
}

fn finish_creating(ctx: &mut Context<'_>, created: Result<FolderId, WorkspaceError>) {
    match created {
        Ok(folder) => sidebar::start_renaming(ctx, Renaming::Item(folder.into())),
        Err(error) => ctx.explain(&error),
    }
}

fn toggle(ctx: &mut Context<'_>, folder: FolderId) {
    let workspace = ctx.workspace_mut();
    if let Some(collapsed) = workspace.folder(folder).map(|folder| folder.collapsed) {
        // The folder was just found.
        let _ = workspace.set_collapsed(folder, !collapsed);
    }
}

/// One tab is easily found again in the archive. Several deserve a question.
fn ask_to_delete(ctx: &mut Context<'_>, folder: FolderId, content: FolderContent) {
    let workspace = ctx.workspace();
    let Some(name) = workspace.folder(folder).map(|folder| folder.name.clone()) else {
        return;
    };
    let tabs = workspace.tabs_in(folder).len();
    if content == FolderContent::Archive && tabs > 1 {
        let agreed = FolderCommand::DeleteConfirmed { folder, content };
        ctx.confirm(Question::DeleteFolder { name, tabs }, agreed);
    } else {
        delete(ctx, folder, content);
    }
}

fn delete(ctx: &mut Context<'_>, folder: FolderId, content: FolderContent) {
    let now = ctx.now;
    // The folder may have left since the question.
    let _ = ctx.workspace_mut().delete_folder(folder, content, now);
    live::forget_ordinary_folders(ctx);
}
