//! The archive and the history.

mod history;

pub(crate) use history::{forget_list, refused};

use crate::core::Context;
use crate::effect::Effect;
use crate::features::tabs;
use crate::internal_page::{InternalPage, LibrarySection};
use crate::ports::storage::{DocumentKey, HistoryCursor};
use crate::reply::Reply;
use crate::state::{Question, WindowKind};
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
    /// The user agreed.
    ClearArchiveConfirmed,
}

/// Does nothing in a private window, which has no history and forgets everything by itself.
#[derive(Clone, Debug, PartialEq)]
pub enum HistoryCommand {
    /// Of the profile of the current space.
    Search(String),
    LoadMore,
    Delete(i64),
    DeleteHost(String),
    /// Asks for confirmation.
    Clear(Clearing),
    /// The user agreed.
    ClearConfirmed(Clearing),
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
    pub next: Option<HistoryCursor>,
}

impl HistoryList {
    pub const fn has_more(&self) -> bool {
        self.next.is_some()
    }
}

pub(crate) fn handle(ctx: &mut Context<'_>, command: LibraryCommand) {
    match command {
        LibraryCommand::Open(section) => open(ctx, section),
        LibraryCommand::SearchArchive(text) => ctx.state.library.archive_query = text,
        LibraryCommand::Restore(tab) => restore(ctx, tab),
        LibraryCommand::RemoveArchived(tab) => {
            // Removing it twice is as good as once.
            let _ = ctx.workspace_mut().remove_from_archive(tab);
            ctx.effect(Effect::ForgetPrevious(DocumentKey::Workspace));
        }
        LibraryCommand::ClearArchive => {
            if !ctx.workspace().archive().is_empty() {
                let agreed = LibraryCommand::ClearArchiveConfirmed;
                ctx.confirm(Question::ClearArchive, agreed);
            }
        }
        LibraryCommand::ClearArchiveConfirmed => {
            ctx.workspace_mut().clear_archive();
            ctx.effect(Effect::ForgetPrevious(DocumentKey::Workspace));
        }
    }
}

pub(crate) fn handle_history(ctx: &mut Context<'_>, command: HistoryCommand) {
    match command {
        HistoryCommand::Search(text) => history::search(ctx, text),
        HistoryCommand::LoadMore => history::load_more(ctx),
        HistoryCommand::Delete(id) => history::delete(ctx, id),
        HistoryCommand::DeleteHost(host) => history::delete_host(ctx, host),
        HistoryCommand::Clear(what) => history::ask_to_clear(ctx, what),
        HistoryCommand::ClearConfirmed(what) => history::clear(ctx, what),
    }
}

pub(crate) fn on_reply(ctx: &mut Context<'_>, reply: Reply) {
    if let Reply::History(page) = reply {
        history::receive(ctx, page);
    }
}

/// Loads the history as soon as it is on screen, however it came there: a relaunch, a change of
/// space, an address.
pub(crate) fn settle(ctx: &mut Context<'_>) {
    let Some(front) = ctx.state.front_window() else {
        return;
    };
    let shown = InternalPage::Library(LibrarySection::History);
    let here = std::mem::replace(&mut ctx.window, front);
    let loaded = ctx.state.library.history.profile;
    if history::profile(ctx) != loaded && is_on_screen(ctx, |page| page == shown) {
        history::reload(ctx);
    }
    ctx.window = here;
}

fn open(ctx: &mut Context<'_>, section: LibrarySection) {
    if ctx.window().is_none_or(|it| it.kind == WindowKind::Mini) {
        return;
    }
    // What was typed last time is not what the user is looking for now.
    if !is_on_screen(ctx, |page| matches!(page, InternalPage::Library(_))) {
        ctx.state.library.archive_query.clear();
        ctx.state.library.history.query.clear();
    }
    tabs::show_internal(ctx, InternalPage::Library(section));
    if section == LibrarySection::History {
        history::reload(ctx);
    }
}

fn is_on_screen(ctx: &Context<'_>, wanted: impl Fn(InternalPage) -> bool) -> bool {
    let panes = ctx.window().map(|window| ctx.state.active_panes(window));
    let mut pages = panes
        .into_iter()
        .flatten()
        .filter_map(|tab| ctx.state.internal_page(tab));
    pages.any(wanted)
}

fn restore(ctx: &mut Context<'_>, tab: TabId) {
    let Some(here) = ctx.window().map(|window| window.space) else {
        return;
    };
    let now = ctx.now;
    match ctx.workspace_mut().restore(tab, here, now) {
        Ok(_) => tabs::activate_tab(ctx, tab),
        Err(error) => ctx.explain(&error),
    }
}
