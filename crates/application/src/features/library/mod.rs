//! The archive and the history.

use crate::asks::AskId;
use crate::core::Context;
use crate::internal_page::LibrarySection;
use crate::ports::storage::HistoryCursor;
use crate::reply::Reply;
use solstice_domain::ids::{ProfileId, TabId};
use solstice_domain::library::{HistoryEntry, TimeRange};

#[derive(Clone, Debug, PartialEq)]
pub enum LibraryCommand {
    Open(LibrarySection),
    SearchArchive(String),
    /// Puts the tab back in the space it came from, and shows it.
    Restore(TabId),
    RemoveArchived(TabId),
    /// Asks for confirmation.
    ClearArchive,
}

#[derive(Clone, Debug, PartialEq)]
pub enum HistoryCommand {
    /// Of the profile of the current space.
    Search(String),
    LoadMore,
    Delete(i64),
    DeleteHost(String),
    /// Asks for confirmation.
    Clear(Clearing),
}

/// What to forget about the profile of the current space.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Clearing {
    pub range: TimeRange,
    pub history: bool,
    /// Cookies and what sites store. The engine cannot tell their age: all of it goes.
    pub site_data: bool,
    pub cache: bool,
}

/// What the library page shows.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Library {
    pub archive_query: String,
    pub history: HistoryList,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct HistoryList {
    /// Whose history is loaded.
    pub profile: Option<ProfileId>,
    pub query: String,
    /// Most recent first.
    pub entries: Vec<HistoryEntry>,
    pub loading: bool,
    /// Where the next page starts; `None` when everything is loaded.
    pub(crate) next: Option<HistoryCursor>,
    pub(crate) ask: Option<AskId>,
}

impl HistoryList {
    pub const fn has_more(&self) -> bool {
        self.next.is_some()
    }
}

pub(crate) fn handle(ctx: &mut Context<'_>, command: LibraryCommand) {
    let _ = (ctx, command);
}

pub(crate) fn handle_history(ctx: &mut Context<'_>, command: HistoryCommand) {
    let _ = (ctx, command);
}

pub(crate) fn on_reply(ctx: &mut Context<'_>, ask: AskId, reply: Reply) {
    let _ = (ctx, ask, reply);
}
