//! Tabs that leave the sidebar with what held them: a folder, a space, a feed.

use crate::core::Context;
use crate::features::tabs;
use solstice_domain::ids::{ItemId, SpaceId, TabId, WindowId};
use solstice_domain::workspace::Workspace;

/// Whether an item can be shown in a space. A favourite can in every space of its profile.
pub(crate) fn belongs_to(workspace: &Workspace, item: impl Into<ItemId>, space: SpaceId) -> bool {
    let (Some(location), Some(space)) = (workspace.locate(item), workspace.space(space)) else {
        return false;
    };
    location
        .space
        .map_or(location.profile == space.profile, |id| id == space.id)
}

/// Closes the pages of tabs that just left. The windows that showed one of them go back to the
/// tab they showed before.
pub(crate) fn tabs_left(ctx: &mut Context<'_>, gone: &[TabId]) {
    let is_gone = |tab: &TabId| gone.contains(tab);
    ctx.state.pages.retain(|tab, _| !is_gone(tab));
    if ctx.state.mini_player.is_some_and(|it| is_gone(&it.tab)) {
        ctx.state.mini_player = None;
    }
    let mut empty: Vec<WindowId> = Vec::new();
    for window in ctx.state.windows.values_mut() {
        if window.active.get(&window.space).is_some_and(is_gone) {
            empty.push(window.id);
        }
        window.active.retain(|_, tab| !is_gone(tab));
        window.recent.retain(|tab| !is_gone(tab));
    }
    let here = ctx.window;
    for window in empty {
        ctx.window = window;
        show_previous(ctx);
    }
    ctx.window = here;
}

fn show_previous(ctx: &mut Context<'_>) {
    let previous = ctx.window().and_then(|window| {
        let mut recent = window.recent.iter().copied();
        recent.find(|tab| belongs_to(ctx.workspace(), *tab, window.space))
    });
    if let Some(tab) = previous {
        tabs::activate_tab(ctx, tab);
    }
}
