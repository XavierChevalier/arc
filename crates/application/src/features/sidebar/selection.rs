//! Several rows chosen together, to move or close them at once.

use super::{SelectedOver, sidebar_mut};
use crate::core::Context;
use crate::features::tabs;
use crate::state::{State, Window};
use solstice_domain::ids::{ItemId, TabId};
use std::collections::BTreeSet;

pub(super) fn toggle(ctx: &mut Context<'_>, item: ItemId) {
    if ctx.workspace().locate(item).is_none() {
        return;
    }
    let Some(sidebar) = sidebar_mut(ctx) else {
        return;
    };
    if !sidebar.selection.remove(&item) {
        sidebar.selection.insert(item);
    }
    sidebar.selection_anchor = Some(item);
}

pub(super) fn extend_to(ctx: &mut Context<'_>, item: ItemId) {
    let Some(window) = ctx.window() else {
        return;
    };
    let rows = visible_rows(ctx.state, window);
    let position = |item: ItemId| rows.iter().position(|row| *row == item);
    let Some(end) = position(item) else {
        return;
    };
    let anchor = window
        .sidebar
        .selection_anchor
        .or_else(|| ctx.state.active_item(window))
        .filter(|anchor| rows.contains(anchor))
        .unwrap_or(item);
    let start = position(anchor).unwrap_or(end);
    let range = rows[start.min(end)..=start.max(end)].iter().copied();
    let selection: BTreeSet<ItemId> = range.collect();
    if let Some(sidebar) = sidebar_mut(ctx) {
        sidebar.selection = selection;
        sidebar.selection_anchor = Some(anchor);
    }
}

/// What is left of a selection and the tab it was made over; `None` when it has to go.
pub(super) fn settled(state: &State, window: &Window) -> Option<(BTreeSet<ItemId>, Option<TabId>)> {
    let over = state.active_tab(window);
    match window.sidebar.selected_over {
        SelectedOver::Tab(tab) if tab != over => return None,
        SelectedOver::Tab(_) | SelectedOver::Unnoticed => {}
    }
    let workspace = state.workspace_of(window);
    let mut rows = window.sidebar.selection.clone();
    rows.retain(|item| tabs::belongs_to(workspace, *item, window.space));
    (!rows.is_empty()).then_some((rows, over))
}

fn visible_rows(state: &State, window: &Window) -> Vec<ItemId> {
    state
        .workspace_of(window)
        .visible_rows(window.space, state.active_tab(window))
        .into_iter()
        .map(|row| row.item)
        .collect()
}
