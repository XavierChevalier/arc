//! Folders, and live folders kept in step with a feed.

use crate::core::Context;
use crate::reply::Reply;
use solstice_domain::ids::{FolderId, ItemId, SpaceId};
use solstice_domain::time::Timestamp;
use solstice_domain::workspace::FolderContent;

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
    /// Asks for confirmation when tabs would go away.
    Delete {
        folder: FolderId,
        content: FolderContent,
    },
    /// Opens the editor of live folders, for a new one or an existing folder.
    EditFeed(Option<FolderId>),
    /// Changes the address in the editor.
    DraftFeed(String),
    /// Picks one of the feeds a web page announces.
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

pub(crate) fn handle(ctx: &mut Context<'_>, command: FolderCommand) {
    let _ = (ctx, command);
}

pub(crate) fn on_reply(ctx: &mut Context<'_>, folder: FolderId, reply: Reply) {
    let _ = (ctx, folder, reply);
}

pub(crate) fn on_draft_reply(ctx: &mut Context<'_>, reply: Reply) {
    let _ = (ctx, reply);
}

pub(crate) fn tick(ctx: &mut Context<'_>) {
    let _ = ctx;
}
