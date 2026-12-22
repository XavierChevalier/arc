//! What a window shows once the tab on screen is gone.

use crate::features::tabs;
use crate::state::{State, Window};
use solstice_domain::ids::{SpaceId, TabId};
use solstice_domain::workspace::Section;
use std::collections::BTreeMap;

/// What a window showed before an event.
#[derive(Debug)]
pub(super) struct Glimpse {
    space: SpaceId,
    active: BTreeMap<SpaceId, TabId>,
    /// The tabs side by side, the active one included.
    pub(super) panes: Vec<TabId>,
    /// The tabs of the sidebar, those that follow the active one first, then the previous ones
    /// from the closest.
    around: Vec<TabId>,
}

impl Glimpse {
    pub(super) fn of(state: &State, window: &Window) -> Self {
        let workspace = state.workspace_of(window);
        let order = workspace.tab_order(window.space, state.active_tab(window));
        let row = state.active_item(window);
        let place = order.iter().position(|item| Some(*item) == row);
        let (before, after) = order.split_at(place.unwrap_or_default());
        let around = after.iter().skip(1).chain(before.iter().rev());
        Self {
            space: window.space,
            active: window.active.clone(),
            panes: state.active_panes(window),
            around: around.flat_map(|item| workspace.tabs_in(*item)).collect(),
        }
    }
}

/// Gives every space of a window that lost its tab another one, or nothing to show.
pub(super) fn succeed(state: &mut State, window: &mut Window, before: Option<&Glimpse>) {
    let had_one = before.map(|before| before.active.keys().copied().collect());
    let spaces: Vec<SpaceId> = had_one.unwrap_or_default();
    let is_valid = |state: &State, window: &Window, space: SpaceId, tab: TabId| {
        tabs::belongs_to(state.workspace_of(window), tab, space)
    };
    let mut active = std::mem::take(&mut window.active);
    active.retain(|space, tab| is_valid(state, window, *space, *tab));
    for space in spaces {
        if !active.contains_key(&space)
            && let Some(before) = before
            && let Some(tab) = successor(state, window, space, before)
        {
            active.insert(space, tab);
        }
    }
    window.active = active;
}

/// The pane that is left, else the tab used before in that space, else a neighbour. A neighbour
/// must be of the day or already loaded: closing a tab does not wake another one up.
fn successor(state: &State, window: &Window, space: SpaceId, before: &Glimpse) -> Option<TabId> {
    let workspace = state.workspace_of(window);
    let fits = |tab: &&TabId| tabs::belongs_to(workspace, **tab, space);
    let is_loaded = |tab: &&TabId| state.pages.contains_key(tab);
    let is_awake = |tab: &&TabId| {
        let location = workspace.locate(**tab);
        let is_of_the_day = location.is_some_and(|location| location.section == Section::Today);
        is_of_the_day || is_loaded(tab)
    };
    let is_current = space == before.space;
    let panes = before.panes.iter().filter(|_| is_current);
    let around = before.around.iter().filter(|_| is_current);
    panes
        .filter(is_loaded)
        .chain(&window.recent)
        .chain(around.filter(is_awake))
        .find(fits)
        .copied()
}
