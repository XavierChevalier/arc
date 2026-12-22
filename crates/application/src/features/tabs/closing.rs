//! Tabs leaving the sidebar, or only the memory.
//!
//! A page closed alone may object: the engine is asked, and the tab leaves when the page is gone.
//! What is shown instead is decided for every feature in [`crate::features::windows`].

use super::opening::is_tools;
use super::{activate_tab, aging, on_screen, workspace_of};
use crate::core::Context;
use crate::features::toasts::{self, Message, Offer};
use crate::features::windows;
use crate::internal_page::InternalPage;
use crate::ports::engine::{EngineEvent, EngineRequest};
use crate::state::{Arrival, LivePage, State};
use solstice_domain::ids::{ItemId, TabId};
use solstice_domain::page::Page;
use solstice_domain::time::Timestamp;
use solstice_domain::workspace::{ArchiveReason, Closed, Departed, Workspace, WorkspaceError};

/// What becomes of a tab once its page is gone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Farewell {
    /// Kept tabs stay in the sidebar, the others go to the archive.
    Close,
    /// To the archive, even when it was kept.
    Remove,
    /// The page closed itself: opening it again would make no sense.
    Forget,
    /// The tab stays, only its memory is freed.
    Unload,
}

pub(super) fn close(ctx: &mut Context<'_>, item: ItemId) {
    match item {
        ItemId::Tab(tab) => ask_to_close(ctx, tab, Farewell::Close),
        ItemId::Split(_) | ItemId::Folder(_) => close_together(ctx, &[item]),
    }
}

pub(super) fn remove(ctx: &mut Context<'_>, item: ItemId) {
    match item {
        ItemId::Tab(tab) => ask_to_close(ctx, tab, Farewell::Remove),
        ItemId::Split(_) | ItemId::Folder(_) => close_many(ctx, |workspace, now| {
            workspace.archive_item(item, ArchiveReason::Closed, now)
        }),
    }
}

/// Whether a page can have something to lose.
pub(crate) fn may_object(live: &LivePage) -> bool {
    !live.page.is_broken() && !live.page.is_blank()
}

/// Closes the page of a tab, a preview or a mini window. It may object, unless it is asked a
/// second time.
pub(crate) fn ask_to_close(ctx: &mut Context<'_>, tab: TabId, farewell: Farewell) {
    let mut page = ctx.state.pages.get_mut(&tab);
    match page.take_if(|live| may_object(live)) {
        Some(live) => {
            live.closing = farewell != Farewell::Unload;
            live.farewell = Some(farewell);
            ctx.engine(EngineRequest::Close { tab });
        }
        None => finish(ctx, tab, farewell),
    }
}

/// Closes a tab opened for a file, which has no page to show. One that the user keeps stays.
pub(crate) fn leave_after_file(ctx: &mut Context<'_>, tab: TabId) {
    let live = ctx.state.page(tab);
    let brought_only_a_file = live.is_some_and(|live| live.arrival == Arrival::Awaited);
    let is_passing = workspace_of(ctx.state, tab)
        .and_then(|workspace| workspace.locate(tab))
        .is_some_and(|location| !location.section.is_kept());
    if brought_only_a_file && is_passing {
        ask_to_close(ctx, tab, Farewell::Forget);
    }
}

/// The user would rather stay on the page than lose what is in it, whether it was about to close or
/// to go elsewhere.
pub(crate) fn keep(ctx: &mut Context<'_>, tab: TabId) {
    forget_closing(ctx, tab);
    if let Some(live) = ctx.state.pages.get_mut(&tab) {
        live.page.loading = false;
    }
}

/// The tab found another place while its page was making up its mind.
pub(crate) fn forget_closing(ctx: &mut Context<'_>, tab: TabId) {
    if let Some(live) = ctx.state.pages.get_mut(&tab) {
        live.closing = false;
        live.farewell = None;
    }
}

/// A page that objects to being unloaded stays: the user asked for nothing, and is not disturbed.
/// Tells whether the question is thus settled.
pub(crate) fn spares(ctx: &mut Context<'_>, fact: &EngineEvent) -> bool {
    let EngineEvent::LeavePageAsked { request, tab } = fact else {
        return false;
    };
    let now = ctx.now;
    let Some(live) = ctx.state.pages.get_mut(tab) else {
        return false;
    };
    if live.closing {
        show_question(ctx, *tab);
        return false;
    }
    if live.farewell != Some(Farewell::Unload) {
        return false;
    }
    if windows::departure(ctx.state, *tab).is_some() {
        windows::object(ctx, *tab);
        return false;
    }
    let Some(live) = ctx.state.pages.get_mut(tab) else {
        return false;
    };
    // Not to be asked again at the next tick.
    live.shown_at = now;
    aging::touch(ctx, *tab);
    keep(ctx, *tab);
    ctx.engine(EngineRequest::AnswerLeavePage {
        request: *request,
        leave: false,
    });
    true
}

/// A question about a tab in the background would wait there unseen.
fn show_question(ctx: &mut Context<'_>, tab: TabId) {
    if ctx.state.shown_in(tab).is_none() {
        windows::stand_by(ctx, tab);
        activate_tab(ctx, tab);
    }
}

/// The page is gone, whoever closed it.
pub(crate) fn closed(ctx: &mut Context<'_>, tab: TabId) {
    let Some(live) = ctx.state.pages.remove(&tab) else {
        return;
    };
    match live.farewell {
        Some(Farewell::Unload) => aging::unloaded(ctx),
        Some(farewell) if live.closing => finish(ctx, tab, farewell),
        _ if is_tools(&live.page.url) => finish(ctx, tab, Farewell::Forget),
        // Nobody asked. If the tab is on screen, it gets another page.
        _ => {}
    }
}

fn finish(ctx: &mut Context<'_>, tab: TabId, farewell: Farewell) {
    ctx.state.pages.remove(&tab);
    let now = ctx.now;
    // Previews and mini windows leave with their page.
    let Some(workspace) = workspace_of(ctx.state, tab) else {
        return;
    };
    let is_kept = workspace
        .locate(tab)
        .is_some_and(|location| location.section.is_kept());
    // The tab was just found: nothing can be refused.
    let _ = match farewell {
        Farewell::Unload => return,
        Farewell::Close | Farewell::Forget if is_kept => {
            // A closed pane leaves its split, or it would load again with the others. A tab that
            // is in none stays where it is.
            let _ = workspace.remove_pane(tab);
            forget_in_windows(ctx.state, &[tab]);
            return;
        }
        Farewell::Forget => workspace.remove(tab),
        Farewell::Close | Farewell::Remove => {
            workspace.archive_item(tab, ArchiveReason::Closed, now)
        }
    };
    let _ = drop_worthless(workspace, vec![tab]);
}

/// Closes rows as one gesture, without asking their pages.
fn close_together(ctx: &mut Context<'_>, items: &[ItemId]) {
    let (now, before) = (ctx.now, ctx.workspace().clone());
    let workspace = ctx.workspace_mut();
    let (mut archived, mut kept) = (Vec::new(), Vec::new());
    for item in items {
        match workspace.close(*item, now) {
            Ok(Closed::Archived(tabs)) => archived.extend(tabs),
            Ok(Closed::Kept(tabs)) => kept.extend(tabs),
            // It left with a previous one.
            Err(_) => {}
        }
    }
    let archived = drop_worthless(workspace, archived).len();
    ctx.state.pages.retain(|tab, _| !kept.contains(tab));
    forget_in_windows(ctx.state, &kept);
    offer_undo(ctx, archived, &before);
}

pub(super) fn close_selection(ctx: &mut Context<'_>) {
    let Some(window) = ctx.window_mut() else {
        return;
    };
    let selection: Vec<_> = window.sidebar.selection.iter().copied().collect();
    window.sidebar.clear_selection();
    match selection[..] {
        [item] => close(ctx, item),
        _ => close_together(ctx, &selection),
    }
}

pub(super) fn clear_today(ctx: &mut Context<'_>) {
    let Some(space) = ctx.window().map(|window| window.space) else {
        return;
    };
    let kept: Vec<ItemId> = on_screen(ctx.state).collect();
    close_many(ctx, |workspace, now| {
        workspace.clear_today(space, &kept, now)
    });
}

/// Archives several tabs at once. Their pages close with them.
pub(super) fn close_many(
    ctx: &mut Context<'_>,
    archive: impl FnOnce(&mut Workspace, Timestamp) -> Result<Vec<TabId>, WorkspaceError>,
) {
    let (now, before) = (ctx.now, ctx.workspace().clone());
    let workspace = ctx.workspace_mut();
    match archive(workspace, now) {
        Ok(tabs) => {
            let archived = drop_worthless(workspace, tabs).len();
            offer_undo(ctx, archived, &before);
        }
        Err(error) => ctx.explain(&error),
    }
}

/// The archive only knows tabs: how they were arranged is in the workspace of before.
fn offer_undo(ctx: &mut Context<'_>, archived: usize, before: &Workspace) {
    if archived > 1 {
        let message = Message::TabsArchived(archived);
        let rows = ctx.workspace().departed_since(before);
        let undo = super::TabCommand::UndoClose(rows).into();
        toasts::show(ctx, message, Some((Offer::Undo, undo)));
    }
}

/// Blank pages, developer tools and what is always at hand do not deserve a place in the archive.
/// Returns the others.
pub(super) fn drop_worthless(workspace: &mut Workspace, tabs: Vec<TabId>) -> Vec<TabId> {
    let is_worthless = |tab: &TabId| {
        let archived = workspace
            .archive()
            .iter()
            .find(|entry| entry.tab.id == *tab);
        archived.is_some_and(|entry| {
            let url = entry.tab.url.as_str();
            is_tools(url)
                || Page::new(*tab, url).is_blank()
                || InternalPage::parse(url).is_some_and(InternalPage::is_always_at_hand)
        })
    };
    let (worthless, worthy): (Vec<_>, Vec<_>) = tabs.into_iter().partition(is_worthless);
    for tab in worthless {
        // It was just found there.
        let _ = workspace.remove_from_archive(tab);
    }
    worthy
}

pub(super) fn undo(ctx: &mut Context<'_>, rows: &[Departed]) {
    let Some(space) = ctx.window().map(|window| window.space) else {
        return;
    };
    let now = ctx.now;
    // The space on screen exists: nothing can be refused.
    let _ = ctx.workspace_mut().bring_back(rows, space, now);
}

pub(super) fn reopen(ctx: &mut Context<'_>) {
    windows::enter(ctx);
    let Some(space) = ctx.window().map(|window| window.space) else {
        return;
    };
    let now = ctx.now;
    match ctx.workspace_mut().reopen_last_closed(space, now) {
        Ok(Some(tab)) => activate_tab(ctx, tab),
        Ok(None) => {}
        Err(error) => ctx.explain(&error),
    }
}

/// Windows no longer show these tabs, nor go back to them by themselves.
pub(super) fn forget_in_windows(state: &mut State, tabs: &[TabId]) {
    for window in state.windows.values_mut() {
        window.active.retain(|_, tab| !tabs.contains(tab));
        window.recent.retain(|tab| !tabs.contains(tab));
    }
}
