//! What happens to tabs nobody looks at: their page leaves the memory, then they leave the
//! sidebar.

use super::closing::{Farewell, ask_to_close, drop_worthless, forget_in_windows};
use super::workspace_of;
use crate::core::Context;
use crate::state::State;
use solstice_domain::ids::{ItemId, TabId};
use solstice_domain::page::Page;
use solstice_domain::time::MINUTE;
use std::collections::BTreeSet;

/// How well the last use of a tab that plays is known. The sidebar is saved each time it changes,
/// and the shortest delay before a tab leaves is counted in hours.
const PRECISION: i64 = 10 * MINUTE;

pub(super) fn tick(ctx: &mut Context<'_>) {
    follow_the_sound(ctx);
    archive_forgotten(ctx);
    free_memory(ctx);
}

/// Listening to a tab is using it: what makes it leave is counted from the end of the sound, not
/// from the last time it was on screen.
fn follow_the_sound(ctx: &mut Context<'_>) {
    let now = ctx.now;
    let pages = ctx.state.pages.iter_mut();
    let heard: Vec<TabId> = pages
        .filter(|(_, live)| is_heard(&live.page))
        .map(|(tab, live)| {
            live.shown_at = now;
            *tab
        })
        .collect();
    for tab in heard {
        let known = ctx.state.workspace_with(tab).and_then(|all| all.tab(tab));
        if known.is_some_and(|known| now.since(known.last_active_at) >= PRECISION) {
            touch(ctx, tab);
        }
    }
}

fn is_heard(page: &Page) -> bool {
    page.audible || page.media.as_ref().is_some_and(|media| media.playing)
}

/// The tab was used just now: its time in the sidebar starts again.
pub(crate) fn touch(ctx: &mut Context<'_>, tab: TabId) {
    let known = ctx.state.workspace_with(tab).and_then(|all| all.tab(tab));
    if known.is_some_and(|known| known.last_active_at < ctx.now)
        && let Some(workspace) = workspace_of(ctx.state, tab)
    {
        // The tab was just found.
        let _ = workspace.touch(tab, ctx.now);
    }
}

/// A row leaves after its pages: one with something to lose objects, and keeps its row.
pub(super) fn archive_forgotten(ctx: &mut Context<'_>) {
    let mut spared = in_use(ctx.state);
    let idle = ctx.state.workspace.idle_rows(&spared, ctx.now);
    if idle.is_empty() {
        return;
    }
    let tabs = idle
        .iter()
        .flat_map(|row| ctx.state.workspace.tabs_in(*row));
    // Asking twice would close them whatever they say.
    let can_be_asked = |tab: &TabId| {
        let live = ctx.state.page(*tab);
        live.is_some_and(|live| live.farewell.is_none())
    };
    let asked: Vec<TabId> = tabs.filter(can_be_asked).collect();
    for tab in asked {
        ask_to_close(ctx, tab, Farewell::Unload);
    }
    // Those that agree come back here, once their page is gone.
    spared.extend(ctx.state.pages.keys().copied().map(ItemId::from));
    // Asking for the workspace to change it counts as a change, and this happens at every tick.
    if ctx.state.workspace.idle_rows(&spared, ctx.now).is_empty() {
        return;
    }
    let workspace = &mut *ctx.state.workspace;
    let expired = workspace.expire(&spared, ctx.now);
    drop_worthless(workspace, expired);
}

/// The page of a tab was put aside. The last one of those that were asked to leave brings the
/// others along, so that the archive lists them in the order of the sidebar.
pub(super) fn unloaded(ctx: &mut Context<'_>) {
    let mut pages = ctx.state.pages.values();
    if pages.all(|live| live.farewell != Some(Farewell::Unload)) {
        archive_forgotten(ctx);
    }
}

/// What is on screen, and what waits for an answer.
fn in_use(state: &State) -> Vec<ItemId> {
    let on_screen = state.placements().into_keys();
    let asking = state.prompts.iter().map(|prompt| prompt.tab);
    on_screen.chain(asking).map(ItemId::from).collect()
}

fn free_memory(ctx: &mut Context<'_>) {
    let limit = i64::from(ctx.state.settings.discard_after_minutes).saturating_mul(MINUTE);
    if limit == 0 {
        return;
    }
    let in_use: BTreeSet<_> = in_use(ctx.state).into_iter().collect();
    let forgotten: Vec<_> = ctx
        .state
        .pages
        .iter()
        .filter(|(tab, live)| {
            !in_use.contains(&ItemId::from(**tab))
                && live.farewell.is_none()
                // The user will want it to go on from there.
                && !live.paused
                && ctx.now.since(live.shown_at) >= limit
                && live.page.can_be_unloaded()
        })
        .map(|(tab, _)| *tab)
        .filter(|tab| ctx.state.workspace_with(*tab).is_some())
        .collect();
    for tab in forgotten {
        ask_to_close(ctx, tab, Farewell::Unload);
    }
}

/// The user frees the memory of a page. One that is on screen gives its place to another tab, and
/// takes the panes beside it along.
pub(super) fn unload(ctx: &mut Context<'_>, tab: TabId) {
    let Some(workspace) = ctx.state.workspace_with(tab) else {
        return;
    };
    let tabs = if ctx.state.shown_in(tab).is_some() {
        workspace.tabs_in(workspace.row_of(tab))
    } else {
        vec![tab]
    };
    ctx.state.pages.retain(|tab, _| !tabs.contains(tab));
    forget_in_windows(ctx.state, &tabs);
}
