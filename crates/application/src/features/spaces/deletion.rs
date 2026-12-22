use super::{SpaceCommand, switching};
use crate::core::Context;
use crate::features::sidebar;
use crate::state::{Question, WindowKind};
use solstice_domain::ids::{SpaceId, WindowId};
use solstice_domain::workspace::WorkspaceError;

pub(super) fn ask(ctx: &mut Context<'_>, space: SpaceId) {
    let workspace = &ctx.state.workspace;
    let Some(name) = workspace.space(space).map(|space| space.name.clone()) else {
        return;
    };
    let tabs = workspace.tab_count_of(space);
    if tabs > 0 && workspace.spaces().len() > 1 {
        let question = Question::DeleteSpace { name, tabs };
        ctx.confirm(question, SpaceCommand::DeleteConfirmed(space));
    } else {
        delete(ctx, space);
    }
}

/// The windows that showed the space move to its neighbour, and its tabs go to the archive.
pub(super) fn delete(ctx: &mut Context<'_>, space: SpaceId) {
    let spaces = ctx.state.workspace.spaces();
    let Some(index) = spaces.iter().position(|other| other.id == space) else {
        return;
    };
    let neighbour = spaces
        .get(index + 1)
        .or_else(|| spaces.get(index.checked_sub(1)?));
    let Some(neighbour) = neighbour.map(|space| space.id) else {
        ctx.explain(&WorkspaceError::LastSpace);
        return;
    };
    leave(ctx, space, neighbour);
    // It exists and is not the last one: nothing to refuse.
    if let Ok(tabs) = ctx.state.workspace.delete_space(space, ctx.now) {
        sidebar::tabs_left(ctx, &tabs);
    }
}

fn leave(ctx: &mut Context<'_>, space: SpaceId, neighbour: SpaceId) {
    let here = ctx.window;
    let windows: Vec<WindowId> = ctx.state.windows.keys().copied().collect();
    for id in windows {
        ctx.window = id;
        let Some(window) = ctx.window_mut() else {
            continue;
        };
        window.active.remove(&space);
        match window.kind {
            _ if window.space != space => {}
            // Nothing is on screen there but the page: only its destination changes.
            WindowKind::Mini => window.space = neighbour,
            WindowKind::Main | WindowKind::Private => switching::enter(ctx, neighbour),
        }
    }
    ctx.window = here;
}
