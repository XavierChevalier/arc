//! Opening and closing windows.

use crate::core::Context;
use crate::effect::Effect;
use crate::features::tabs;
use crate::ports::vocabulary::Text;
use crate::state::{SavedWindow, Session, Window, WindowKind};
use solstice_domain::ids::{SpaceId, WindowId};
use solstice_domain::workspace::Workspace;

/// Opens an empty window and makes it the current one.
pub(crate) fn open(ctx: &mut Context<'_>, kind: WindowKind) -> WindowId {
    if kind == WindowKind::Private && ctx.state.private.is_none() {
        let name = ctx.text(&Text::PrivateSpace);
        ctx.state.private = Some(Workspace::new_private(&mut ctx.state.ids, &name));
    }
    let space = first_space(ctx, kind);
    let id = ctx.state.ids.allocate();
    let mut window = Window::new(id, kind, space);
    if let Some(model) = ctx.window().filter(|model| model.kind == kind) {
        window.space = model.space;
        window.sidebar.docked = model.sidebar.docked;
        window.sidebar.width = model.sidebar.width;
    }
    add(ctx, window);
    id
}

/// Opens the windows of the last session, or a first one.
pub(crate) fn restore(ctx: &mut Context<'_>, session: &Session) {
    let saved: &[SavedWindow] = if ctx.state.settings.restore_session {
        &session.windows
    } else {
        &[]
    };
    // The window used last comes first in the session, and must be opened last.
    for saved in saved.iter().rev() {
        let id = ctx.state.ids.allocate();
        let known = ctx.state.workspace.space(saved.space).map(|space| space.id);
        let space = known.unwrap_or_else(|| first_space(ctx, WindowKind::Main));
        let mut window = Window::new(id, WindowKind::Main, space);
        window.active.clone_from(&saved.active);
        window.sidebar.docked = saved.sidebar_docked;
        window.sidebar.width = saved.sidebar_width;
        window.placement = saved.placement;
        add(ctx, window);
        if let Some(tab) = saved.active.get(&space).copied() {
            tabs::activate_tab(ctx, tab);
        }
    }
    if ctx.state.windows.is_empty() {
        open(ctx, WindowKind::Main);
    }
}

pub(super) fn close(ctx: &mut Context<'_>, id: WindowId) {
    ctx.state.windows.remove(&id);
    ctx.state.focus_order.retain(|other| *other != id);
    if ctx.state.windows.is_empty() {
        ctx.effect(Effect::Quit);
    }
}

fn add(ctx: &mut Context<'_>, window: Window) {
    let id = window.id;
    ctx.state.windows.insert(id, window);
    ctx.state.focus_order.insert(0, id);
    ctx.window = id;
}

fn first_space(ctx: &Context<'_>, kind: WindowKind) -> SpaceId {
    let workspace = match (&ctx.state.private, kind) {
        (Some(private), WindowKind::Private) => private,
        _ => &*ctx.state.workspace,
    };
    // A workspace always has a space.
    workspace
        .spaces()
        .first()
        .map_or(SpaceId(0), |space| space.id)
}
