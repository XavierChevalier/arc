//! Opening, choosing, arranging and closing the rows of the sidebar.

mod aging;
mod arranging;
mod closing;
mod home;
mod opening;
mod titles;

pub(crate) use arranging::{add, belongs_to, space_with_profile};
pub(crate) use closing::{Farewell, ask_to_close, closed, forget_closing, keep, spares};
pub(crate) use home::title_of;
pub(crate) use opening::{
    activate, activate_tab, admit, insert, is_tools, load, open, open_from, open_tab,
    show_internal, space_for, storage_here, storage_of,
};
pub(crate) use titles::{name_internal_pages, row_title, tell as tell_title, tell_all};

use crate::core::Context;
use crate::state::State;
use solstice_domain::ids::{IdSequence, ItemId, SpaceId, TabId};
use solstice_domain::page::Disposition;
use solstice_domain::workspace::{Destination, Workspace};

#[derive(Clone, Debug, PartialEq)]
pub enum TabCommand {
    /// Opens an address chosen by the user.
    Open {
        url: String,
        disposition: Disposition,
    },
    Activate(ItemId),
    /// Kept items (pinned tabs and favourites) stay in the sidebar, unloaded.
    Close(ItemId),
    /// Removes an item for good, even a kept one; it goes to the archive.
    Remove(ItemId),
    CloseSelection,
    CloseOthers(ItemId),
    CloseBelow(ItemId),
    /// Archives the tabs of the day of the current space, except the one on screen.
    ClearToday,
    /// Brings back tabs that were closed together, in the same order.
    UndoClose(Vec<TabId>),
    /// Puts the tabs of the same site next to each other in the day of the current space.
    SortBySite,
    ReopenClosed,
    Duplicate(ItemId),
    TogglePin(ItemId),
    ToggleFavorite(TabId),
    /// A blank name gives the title of the page back.
    Rename {
        item: ItemId,
        name: String,
    },
    Move {
        items: Vec<ItemId>,
        to: Destination,
    },
    MoveToSpace {
        items: Vec<ItemId>,
        space: SpaceId,
    },
    /// Loads the address the tab was pinned with.
    ReturnHome(TabId),
    /// The current address becomes the one the tab returns to.
    SetHome(TabId),
    /// Frees the memory of a page; it loads again when shown.
    Unload(TabId),
    CopyAddress(TabId),
    /// Without the parameters that follow people around.
    CopyCleanAddress(TabId),
    CopyMarkdown(TabId),
}

pub(crate) fn handle(ctx: &mut Context<'_>, command: TabCommand) {
    match command {
        TabCommand::Open { url, disposition } => {
            open(ctx, &url, disposition);
        }
        TabCommand::Activate(item) => activate(ctx, item),
        TabCommand::Close(item) => closing::close(ctx, item),
        TabCommand::Remove(item) => closing::remove(ctx, item),
        TabCommand::CloseSelection => closing::close_selection(ctx),
        TabCommand::CloseOthers(item) => {
            closing::close_many(ctx, |workspace, now| workspace.close_others(item, now));
        }
        TabCommand::CloseBelow(item) => {
            closing::close_many(ctx, |workspace, now| workspace.close_below(item, now));
        }
        TabCommand::ClearToday => closing::clear_today(ctx),
        TabCommand::UndoClose(tabs) => closing::undo(ctx, &tabs),
        TabCommand::SortBySite => arranging::sort_by_site(ctx),
        TabCommand::ReopenClosed => closing::reopen(ctx),
        TabCommand::Duplicate(item) => arranging::duplicate(ctx, item),
        TabCommand::TogglePin(item) => arranging::toggle_pin(ctx, item),
        TabCommand::ToggleFavorite(tab) => arranging::toggle_favorite(ctx, tab),
        TabCommand::Rename { item, name } => arranging::rename(ctx, item, &name),
        TabCommand::Move { items, to } => arranging::move_all(ctx, &items, to),
        TabCommand::MoveToSpace { items, space } => arranging::move_to_space(ctx, &items, space),
        TabCommand::ReturnHome(tab) => home::go_back(ctx, tab),
        TabCommand::SetHome(tab) => home::settle_here(ctx, tab),
        TabCommand::Unload(tab) => aging::unload(ctx, tab),
        TabCommand::CopyAddress(tab) => home::copy_address(ctx, tab),
        TabCommand::CopyCleanAddress(tab) => home::copy_clean_address(ctx, tab),
        TabCommand::CopyMarkdown(tab) => home::copy_markdown(ctx, tab),
    }
}

pub(crate) fn tick(ctx: &mut Context<'_>) {
    aging::tick(ctx);
}

/// The workspace that holds a tab, to change it. Asking counts as a change: compare first.
pub(crate) fn workspace_of(state: &mut State, tab: TabId) -> Option<&mut Workspace> {
    if state.workspace.tab(tab).is_some() {
        return Some(&mut state.workspace);
    }
    state
        .private
        .as_mut()
        .filter(|private| private.tab(tab).is_some())
}

/// Changes the tabs of the current window in a way that creates new things.
pub(crate) fn with_ids<T>(
    ctx: &mut Context<'_>,
    change: impl FnOnce(&mut Workspace, &mut IdSequence) -> T,
) -> T {
    let mut ids = std::mem::take(&mut ctx.state.ids);
    let outcome = change(ctx.workspace_mut(), &mut ids);
    ctx.state.ids = ids;
    outcome
}
