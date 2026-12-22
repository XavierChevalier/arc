//! Going from one space to another. Each window remembers the tab it showed in each space.

use crate::core::Context;
use crate::features::preview::PreviewCommand;
use crate::features::{sidebar, tabs};
use crate::state::WindowKind;
use solstice_domain::ids::SpaceId;
use solstice_domain::layout::SpaceSwipe;

pub(super) fn switch(ctx: &mut Context<'_>, space: SpaceId) {
    let is_known = ctx.workspace().space(space).is_some();
    let Some(window) = ctx.window_mut() else {
        return;
    };
    window.sidebar.swipe = None;
    if is_known && window.kind != WindowKind::Mini && window.space != space {
        enter(ctx, space);
    }
}

/// Shows an existing space in the current window, on the tab chosen last there.
pub(super) fn enter(ctx: &mut Context<'_>, space: SpaceId) {
    if ctx.window().is_some_and(|window| window.preview.is_some()) {
        ctx.run(PreviewCommand::Close);
    }
    let Some(window) = ctx.window_mut() else {
        return;
    };
    window.space = space;
    window.covering_tab = None;
    window.page_menu = None;
    window.sidebar.clear_selection();
    window.sidebar.stop_renaming();
    let Some(tab) = window.active.get(&space).copied() else {
        return;
    };
    if sidebar::belongs_to(ctx.workspace(), tab, space) {
        tabs::activate_tab(ctx, tab);
    } else if let Some(window) = ctx.window_mut() {
        window.active.remove(&space);
    }
}

/// Goes to a neighbour in the horizon, if there is one on that side.
pub(super) fn step(ctx: &mut Context<'_>, by: isize) {
    let spaces = ctx.workspace().spaces();
    let neighbour = position(ctx)
        .and_then(|at| at.checked_add_signed(by))
        .and_then(|at| spaces.get(at))
        .map(|space| space.id);
    if let Some(space) = neighbour {
        switch(ctx, space);
    }
}

pub(super) fn swipe(ctx: &mut Context<'_>, distance: f32) {
    if let Some(window) = ctx.window_mut()
        && window.kind != WindowKind::Mini
        && distance.is_finite()
    {
        let travelled = window.sidebar.swipe.unwrap_or(0.0);
        window.sidebar.swipe = Some(travelled + distance);
    }
}

/// The fingers left: the strip comes to rest on a space.
pub(super) fn end_swipe(ctx: &mut Context<'_>, velocity: f32) {
    let Some(window) = ctx.window() else {
        return;
    };
    let (Some(travelled), Some(current)) = (window.sidebar.swipe, position(ctx)) else {
        return;
    };
    let sidebar = ctx.state.layout(window).sidebar;
    let spaces = ctx.workspace().spaces();
    let swipe = SpaceSwipe {
        width: sidebar.map_or(window.sidebar.width, |sidebar| sidebar.width),
        current,
        count: spaces.len(),
    };
    let settled = spaces.get(swipe.settle(travelled, velocity));
    if let Some(space) = settled.map(|space| space.id) {
        switch(ctx, space);
    }
}

fn position(ctx: &Context<'_>) -> Option<usize> {
    let current = ctx.window()?.space;
    let mut spaces = ctx.workspace().spaces().iter();
    spaces.position(|space| space.id == current)
}
