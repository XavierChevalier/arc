//! Opening, choosing, arranging and closing the rows of the sidebar.

mod aging;
mod arranging;
mod closing;
mod home;
mod opening;
mod stepping;
mod titles;

pub(crate) use aging::touch;
pub(crate) use arranging::{add, belongs_to, used_before};
pub(crate) use closing::{
    Farewell, ask_to_close, closed, forget_closing, keep, leave_after_file, may_object, spares,
};
pub(crate) use home::title_of;
pub(crate) use opening::{
    activate, activate_tab, admit, insert, is_tools, load, open, open_from, open_tab,
    show_internal, space_for, storage_here,
};
pub(crate) use stepping::next_place;
pub(crate) use titles::{name_internal_pages, row_title, tell as tell_title, tell_all};

use crate::core::Context;
use crate::state::State;
use solstice_domain::ids::{ItemId, SpaceId, TabId};
use solstice_domain::page::Disposition;
use solstice_domain::workspace::{Departed, Destination, Workspace};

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
    /// Archives the tabs of the day of the current space, except those a window shows.
    ClearToday,
    /// Brings back rows that were closed together, in their place and in their shape.
    UndoClose(Vec<Departed>),
    /// Puts the tabs of the same site next to each other in the day of the current space.
    SortBySite,
    /// Puts back in this order the rows that are still in the day of that space.
    UndoSort {
        space: SpaceId,
        rows: Vec<ItemId>,
    },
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
    /// Moves a row to the next place above or below, into open folders and out of them.
    Step {
        item: ItemId,
        down: bool,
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
        TabCommand::UndoClose(rows) => closing::undo(ctx, &rows),
        TabCommand::SortBySite => arranging::sort_by_site(ctx),
        TabCommand::UndoSort { space, rows } => arranging::undo_sort(ctx, space, &rows),
        TabCommand::ReopenClosed => closing::reopen(ctx),
        TabCommand::Duplicate(item) => arranging::duplicate(ctx, item),
        TabCommand::TogglePin(item) => arranging::toggle_pin(ctx, item),
        TabCommand::ToggleFavorite(tab) => arranging::toggle_favorite(ctx, tab),
        TabCommand::Rename { item, name } => arranging::rename(ctx, item, &name),
        TabCommand::Move { items, to } => arranging::move_all(ctx, &items, to),
        TabCommand::Step { item, down } => arranging::step(ctx, item, down),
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

/// What the user sees, in any window. Nothing that sweeps tabs away may take it.
pub(crate) fn on_screen(state: &State) -> impl Iterator<Item = ItemId> {
    state.placements().into_keys().map(ItemId::from)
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
