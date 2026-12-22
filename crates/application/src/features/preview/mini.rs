//! Mini windows.

use super::{enter_main, open_page};
use crate::core::Context;
use crate::features::command_bar::{CommandBar, CommandBarCommand};
use crate::features::{tabs, windows};
use crate::state::{Overlay, WindowKind};
use solstice_domain::ids::{SpaceId, TabId};
use solstice_domain::omnibox::CommandBarMode;

/// Opens a page in a window of its own.
pub(crate) fn open_mini(ctx: &mut Context<'_>, url: &str, opener: Option<TabId>) -> Option<TabId> {
    // A private space is not one of those a mini window can send its page to.
    let space =
        tabs::space_for(ctx, opener).filter(|space| ctx.state.workspace.space(*space).is_some());
    windows::open(ctx, WindowKind::Mini);
    if let (Some(window), Some(space)) = (ctx.window_mut(), space) {
        window.space = space;
    }
    fill(ctx, url)
}

/// Opens a mini window that asks for an address.
pub(crate) fn open_waiting(ctx: &mut Context<'_>) {
    windows::open(ctx, WindowKind::Mini);
    ctx.run(CommandBarCommand::Open(CommandBarMode::NewTab));
    // An empty mini window lives as long as its bar.
    if let Some(window) = ctx.window_mut() {
        let bar = || Overlay::CommandBar(CommandBar::default());
        window.overlay.get_or_insert_with(bar);
    }
}

/// Whether the current window is a mini window without a page yet.
pub(crate) fn is_waiting(ctx: &Context<'_>) -> bool {
    ctx.window()
        .is_some_and(|window| window.kind == WindowKind::Mini && window.mini_tab.is_none())
}

/// Gives a mini window its page.
pub(crate) fn fill(ctx: &mut Context<'_>, url: &str) -> Option<TabId> {
    let tab = open_page(ctx, url)?;
    let window = ctx.window_mut()?;
    window.mini_tab = Some(tab);
    window
        .overlay
        .take_if(|overlay| matches!(overlay, Overlay::CommandBar(_)));
    Some(tab)
}

/// The page goes to the sidebar of a main window, alive. The empty mini window closes.
pub(super) fn send_to_space(ctx: &mut Context<'_>, space: SpaceId) {
    let mini = ctx.window;
    let page = ctx.window().and_then(|window| window.mini_tab);
    let Some(tab) = page.filter(|_| ctx.state.workspace.space(space).is_some()) else {
        return;
    };
    enter_main(ctx);
    if let Err(error) = tabs::add(ctx, tab, space) {
        ctx.explain(&error);
        return;
    }
    tabs::forget_closing(ctx, tab);
    if let Some(window) = ctx.state.windows.get_mut(&mini) {
        window.mini_tab = None;
        window.overlay = None;
    }
    tabs::activate_tab(ctx, tab);
}
