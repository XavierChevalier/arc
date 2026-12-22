//! Going through recent tabs while a key is held.

use crate::core::Context;
use crate::features::tabs;
use crate::state::{Overlay, State, Window, WindowKind};
use solstice_domain::ids::{ItemId, TabId};
use std::cmp::Reverse;

/// Beyond, a search is faster than going through them one by one.
const MOST: usize = 10;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SwitcherCommand {
    /// Opens the switcher on the previous tab, then moves.
    Next,
    Previous,
    Choose(TabId),
    /// The key was released.
    Commit,
    Cancel,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Switcher {
    /// Most recently used first: the first one is on screen, unless the window shows nothing.
    pub tabs: Vec<TabId>,
    pub selected: usize,
}

pub(crate) fn handle(ctx: &mut Context<'_>, command: SwitcherCommand) {
    match command {
        SwitcherCommand::Next => step(ctx, true),
        SwitcherCommand::Previous => step(ctx, false),
        SwitcherCommand::Choose(tab) => {
            if close(ctx).is_some_and(|switcher| switcher.tabs.contains(&tab)) {
                tabs::activate_tab(ctx, tab);
            }
        }
        SwitcherCommand::Commit => {
            let chosen = close(ctx).and_then(|all| all.tabs.get(all.selected).copied());
            if let Some(tab) = chosen {
                tabs::activate_tab(ctx, tab);
            }
        }
        SwitcherCommand::Cancel => {
            close(ctx);
        }
    }
}

fn step(ctx: &mut Context<'_>, forward: bool) {
    let Some(window) = ctx.window_mut() else {
        return;
    };
    let Some(Overlay::Switcher(switcher)) = &mut window.overlay else {
        return open(ctx, forward);
    };
    let count = switcher.tabs.len();
    let step = if forward { 1 } else { count - 1 };
    switcher.selected = (switcher.selected + step) % count;
}

/// Whether a step leads to another tab, from the switcher or from the page.
pub(crate) fn can_step(state: &State, window: &Window) -> bool {
    if let Some(switcher) = window.switcher() {
        return switcher.tabs.len() > 1;
    }
    let tabs = recent_tabs(state, window);
    first_elsewhere(state, window, &tabs) < tabs.len()
}

fn open(ctx: &mut Context<'_>, forward: bool) {
    let Some(window) = ctx.window() else {
        return;
    };
    let tabs = recent_tabs(ctx.state, window);
    let nearest = first_elsewhere(ctx.state, window, &tabs);
    if nearest < tabs.len()
        && let Some(window) = ctx.window_mut()
    {
        let selected = if forward { nearest } else { tabs.len() - 1 };
        window.overlay = Some(Overlay::Switcher(Switcher { tabs, selected }));
    }
}

/// The position of the most recent tab that is not on screen already.
fn first_elsewhere(state: &State, window: &Window, tabs: &[TabId]) -> usize {
    let shown = state.active_tab(window);
    usize::from(shown.is_some() && tabs.first() == shown.as_ref())
}

fn close(ctx: &mut Context<'_>) -> Option<Switcher> {
    let overlay = &mut ctx.window_mut()?.overlay;
    match overlay.take_if(|overlay| matches!(overlay, Overlay::Switcher(_)))? {
        Overlay::Switcher(switcher) => Some(switcher),
        _ => None,
    }
}

/// One tab for each row of the space or of its favourites, the most recent first. The tabs of the
/// day complete those shown in this window, which knows none after a launch.
fn recent_tabs(state: &State, window: &Window) -> Vec<TabId> {
    if window.kind == WindowKind::Mini {
        return Vec::new();
    }
    let workspace = state.workspace_of(window);
    let today = workspace.space(window.space).map(|space| &space.today);
    let mut others: Vec<_> = today
        .into_iter()
        .flatten()
        .flat_map(|item| workspace.tabs_in(*item))
        .filter_map(|tab| workspace.tab(tab))
        .collect();
    others.sort_by_key(|tab| Reverse(tab.last_active_at));
    let shown = window.recent.iter().copied();
    let mut rows: Vec<ItemId> = Vec::new();
    shown
        .chain(others.into_iter().map(|tab| tab.id))
        .filter(|tab| tabs::belongs_to(workspace, *tab, window.space))
        .filter(|tab| {
            let row = workspace.row_of(*tab);
            let is_new = !rows.contains(&row);
            rows.push(row);
            is_new
        })
        .take(MOST)
        .collect()
}
