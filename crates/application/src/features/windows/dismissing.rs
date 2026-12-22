//! Escape: closes one thing at a time, the last or the topmost first.

use crate::core::Context;
use crate::features::tweaks::TweakCommand;
use crate::features::{browsing, find, preview};

pub(crate) fn dismiss(ctx: &mut Context<'_>) {
    let id = ctx.window;
    let Some(window) = ctx.window_mut() else {
        return;
    };
    if window.page_menu.take().is_some() || window.overlay.take().is_some() {
        return;
    }
    // The bar of a preview is in the preview; that of the tab below waits for its turn.
    if close_find_bar(ctx) || preview::close(ctx) {
        return;
    }
    let Some(window) = ctx.window_mut() else {
        return;
    };
    if window
        .tweak_editor
        .as_ref()
        .is_some_and(|editor| editor.picking)
    {
        ctx.run(TweakCommand::StopPicking);
        return;
    }
    let sidebar = &mut window.sidebar;
    if sidebar.renaming.is_some() {
        sidebar.stop_renaming();
        return;
    }
    if !sidebar.selection.is_empty() {
        sidebar.clear_selection();
        return;
    }
    browsing::leave_fullscreen(ctx, id);
}

fn close_find_bar(ctx: &mut Context<'_>) -> bool {
    let tab = ctx.window().and_then(|window| ctx.state.seen_tab(window));
    tab.is_some_and(|tab| find::close(ctx, tab))
}
