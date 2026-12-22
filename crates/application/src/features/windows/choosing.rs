//! Which window an event is about, when it is not the one it came from.

use super::open;
use crate::core::Context;
use crate::effect::{Effect, WindowRequest};
use crate::state::WindowKind;
use solstice_domain::ids::{TabId, WindowId};

/// Tabs have no place in a mini window: goes to a main one, opening it if needed.
pub(crate) fn enter(ctx: &mut Context<'_>) {
    let has_sidebar = ctx
        .window()
        .is_some_and(|window| window.kind != WindowKind::Mini);
    if !has_sidebar {
        enter_kind(ctx, WindowKind::Main);
    }
}

/// Goes to the last window of a kind, opening one if needed.
pub(crate) fn enter_kind(ctx: &mut Context<'_>, kind: WindowKind) {
    match last_of(ctx, kind) {
        Some(window) if window == ctx.window => {}
        Some(window) => {
            ctx.window = window;
            raise(ctx);
        }
        None => {
            open(ctx, kind);
        }
    }
}

/// Brings the current window to the front.
pub(crate) fn raise(ctx: &mut Context<'_>) {
    let id = ctx.window;
    let Some(is_focused) = ctx.window().map(|window| window.focused) else {
        return;
    };
    if is_focused && ctx.state.front_window() == Some(id) {
        return;
    }
    ctx.state.focus_order.retain(|other| *other != id);
    ctx.state.focus_order.insert(0, id);
    ctx.effect(Effect::Window(id, WindowRequest::Focus));
}

/// Acts from the window that shows a tab or, when none does, from the last one that could. Tells
/// whether there is one.
pub(crate) fn stand_by(ctx: &mut Context<'_>, tab: TabId) -> bool {
    let private = ctx.state.private.as_ref();
    let is_private = private.is_some_and(|private| private.tab(tab).is_some());
    let kind = if is_private {
        WindowKind::Private
    } else {
        WindowKind::Main
    };
    let shown = ctx.state.shown_in(tab);
    let window = shown.or_else(|| last_of(ctx, kind));
    if let Some(window) = window {
        ctx.window = window;
    }
    window.is_some()
}

/// The current window if it is of that kind, else the one of that kind used last.
fn last_of(ctx: &Context<'_>, kind: WindowKind) -> Option<WindowId> {
    let is_of_kind = |id: &WindowId| {
        let window = ctx.state.window(*id);
        window.is_some_and(|window| window.kind == kind)
    };
    let current = Some(ctx.window).filter(is_of_kind);
    current.or_else(|| ctx.state.focus_order.iter().copied().find(is_of_kind))
}
