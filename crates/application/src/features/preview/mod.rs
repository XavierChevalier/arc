//! A page floating over the current tab, not yet a tab; and mini windows, which hold one page
//! outside any space.

mod mini;

pub(crate) use mini::{fill, is_waiting, open_mini, open_waiting};

use crate::core::Context;
use crate::features::tabs::{self, Farewell};
use crate::features::{splits, windows};
use crate::state::{LivePage, WindowKind};
use solstice_domain::ids::{SpaceId, TabId};
use solstice_domain::page::Disposition;
use solstice_domain::workspace::{SplitSide, WorkspaceError};

#[derive(Clone, Debug, PartialEq)]
pub enum PreviewCommand {
    Open {
        url: String,
    },
    Close,
    /// The page becomes a tab, without loading again.
    Keep,
    /// The page becomes a pane next to the current tab.
    KeepInSplit(SplitSide),
    /// In a mini window: the page moves to a space of a main window, and the mini window closes.
    SendToSpace(SpaceId),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Preview {
    pub tab: TabId,
    /// The tab that was on screen.
    pub opener: Option<TabId>,
}

pub(crate) fn handle(ctx: &mut Context<'_>, command: PreviewCommand) {
    match command {
        PreviewCommand::Open { url } => {
            tabs::open(ctx, &url, Disposition::Preview);
        }
        PreviewCommand::Close => {
            close(ctx);
        }
        PreviewCommand::Keep => keep(ctx),
        PreviewCommand::KeepInSplit(side) => keep_in_split(ctx, side),
        PreviewCommand::SendToSpace(space) => mini::send_to_space(ctx, space),
    }
}

/// A preview floats over a tab on screen, and never over the page of a mini window.
pub(crate) fn fits(ctx: &Context<'_>, opener: Option<TabId>) -> bool {
    let Some(window) = ctx.window() else {
        return false;
    };
    let mut on_screen = ctx.state.active_panes(window);
    // A link followed inside a preview replaces it.
    on_screen.extend(window.preview.map(|preview| preview.tab));
    window.kind != WindowKind::Mini && opener.is_some_and(|tab| on_screen.contains(&tab))
}

/// Shows an address over the active tab, in place of the previous preview.
pub(crate) fn open(ctx: &mut Context<'_>, url: &str) -> Option<TabId> {
    let tab = open_page(ctx, url)?;
    let opener = ctx.state.active_tab(ctx.window()?);
    ctx.window_mut()?.preview = Some(Preview { tab, opener });
    Some(tab)
}

/// A live page that no space holds: its window keeps it.
fn open_page(ctx: &mut Context<'_>, url: &str) -> Option<TabId> {
    let storage = tabs::storage_here(ctx)?;
    let tab = ctx.state.ids.allocate();
    let mut live = LivePage::new(tab, url, storage, ctx.now);
    live.page.loading = true;
    ctx.state.pages.insert(tab, live);
    Some(tab)
}

/// Closes the preview of the current window; its page may object. Tells whether there was one.
pub(crate) fn close(ctx: &mut Context<'_>) -> bool {
    let preview = ctx.window().and_then(|window| window.preview);
    if let Some(preview) = preview {
        tabs::ask_to_close(ctx, preview.tab, Farewell::Close);
    }
    preview.is_some()
}

fn keep(ctx: &mut Context<'_>) {
    if let Some(tab) = settle(ctx) {
        tabs::activate_tab(ctx, tab);
    }
}

fn keep_in_split(ctx: &mut Context<'_>, side: SplitSide) {
    let Some(active) = ctx.window().and_then(|window| ctx.state.active_tab(window)) else {
        return keep(ctx);
    };
    let row = ctx.workspace().row_of(active);
    if ctx.workspace().tabs_in(row).len() >= solstice_domain::workspace::MAX_PANES {
        // The preview stays where it is: the user can still keep it as a tab.
        ctx.explain(&WorkspaceError::SplitFull);
        return;
    }
    if let Some(tab) = settle(ctx) {
        splits::join(ctx, active.into(), tab, side);
    }
}

/// Turns the preview into a tab of the current space.
fn settle(ctx: &mut Context<'_>) -> Option<TabId> {
    let window = ctx.window()?;
    let (preview, space) = (window.preview?, window.space);
    if let Err(error) = tabs::add(ctx, preview.tab, space) {
        ctx.explain(&error);
        return None;
    }
    // The user changed their mind if they were closing it.
    tabs::forget_closing(ctx, preview.tab);
    ctx.window_mut()?.preview = None;
    Some(preview.tab)
}

/// Leaves a mini window for one that has a sidebar, where a page can become a tab.
fn enter_main(ctx: &mut Context<'_>) {
    windows::enter_kind(ctx, WindowKind::Main);
}
