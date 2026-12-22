//! What happens to tabs nobody looks at: their page leaves the memory, then they leave the
//! sidebar.

use super::closing::{Farewell, ask_to_close, drop_worthless, forget_in_windows};
use crate::core::Context;
use solstice_domain::ids::{ItemId, TabId};
use solstice_domain::page::Page;
use solstice_domain::time::MINUTE;
use std::collections::BTreeSet;

pub(super) fn tick(ctx: &mut Context<'_>) {
    archive_forgotten(ctx);
    free_memory(ctx);
}

fn archive_forgotten(ctx: &mut Context<'_>) {
    let on_screen = ctx.state.placements().into_keys();
    let busy = ctx.state.pages.values().filter(|live| is_heard(&live.page));
    let spared: Vec<ItemId> = on_screen
        .chain(busy.map(|live| live.page.tab))
        .map(ItemId::from)
        .collect();
    // Looking for them on a copy: an untouched workspace must not be saved at every tick.
    let mut later = (*ctx.state.workspace).clone();
    let expired = later.expire(&spared, ctx.now);
    if !expired.is_empty() {
        drop_worthless(&mut later, expired);
        *ctx.state.workspace = later;
    }
}

fn is_heard(page: &Page) -> bool {
    page.audible || page.media.as_ref().is_some_and(|media| media.playing)
}

fn free_memory(ctx: &mut Context<'_>) {
    let limit = i64::from(ctx.state.settings.discard_after_minutes).saturating_mul(MINUTE);
    if limit == 0 {
        return;
    }
    let on_screen: BTreeSet<_> = ctx.state.placements().into_keys().collect();
    // A page that waits for an answer cannot be put aside.
    let asking: BTreeSet<_> = ctx.state.prompts.iter().map(|prompt| prompt.tab).collect();
    let forgotten: Vec<_> = ctx
        .state
        .pages
        .iter()
        .filter(|(tab, live)| {
            !on_screen.contains(tab)
                && !asking.contains(tab)
                && live.farewell.is_none()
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
