//! Opening, choosing, arranging and closing the rows of the sidebar.

use crate::core::Context;
use solstice_domain::ids::{ItemId, SpaceId, TabId};
use solstice_domain::page::Disposition;
use solstice_domain::workspace::Destination;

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
    CopyMarkdown(TabId),
}

mod opening;

pub(crate) use opening::{activate, activate_tab, open, show_internal};

pub(crate) fn handle(ctx: &mut Context<'_>, command: TabCommand) {
    match command {
        TabCommand::Open { url, disposition } => {
            open(ctx, &url, disposition);
        }
        TabCommand::Activate(item) => activate(ctx, item),
        _ => {}
    }
}

/// Gives up closing a tab: its page has something to lose, and the user prefers to stay.
pub(crate) fn keep(ctx: &mut Context<'_>, tab: TabId) {
    if let Some(page) = ctx.state.pages.get_mut(&tab) {
        page.closing = false;
    }
}

pub(crate) fn tick(ctx: &mut Context<'_>) {
    let _ = ctx;
}
