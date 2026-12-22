//! The bar appears and goes away.

use super::{CommandBar, asking, start_over};
use crate::core::Context;
use crate::features::windows::WindowCommand;
use crate::internal_page::InternalPage;
use crate::state::{Overlay, Window, WindowKind};
use solstice_domain::ids::TabId;
use solstice_domain::omnibox::CommandBarMode;
use solstice_domain::web_address::address_for_editing;

pub(super) fn open(ctx: &mut Context<'_>, wanted: CommandBarMode) {
    let Some(window) = ctx.window() else {
        return;
    };
    let on_screen = ctx.state.active_tab(window);
    let mode = possible_mode(wanted, on_screen, window.kind);
    if window.command_bar().is_some_and(|bar| bar.mode == mode) {
        // A second press of the shortcut does not throw away what was typed.
        return;
    }
    let target = on_screen
        .filter(|_| matches!(mode, CommandBarMode::EditAddress | CommandBarMode::AddSplit));
    let address = target
        .filter(|_| mode == CommandBarMode::EditAddress)
        .and_then(|tab| editable_address(ctx, tab));
    put_away(ctx);
    if let Some(window) = ctx.window_mut() {
        window.page_menu = None;
        window.overlay = Some(Overlay::CommandBar(CommandBar {
            mode,
            target,
            text: address.unwrap_or_default(),
            ..CommandBar::default()
        }));
        start_over(ctx);
    }
}

/// Without a page there is no address to edit, and nothing to split. A mini window has one page.
fn possible_mode(
    wanted: CommandBarMode,
    on_screen: Option<TabId>,
    kind: WindowKind,
) -> CommandBarMode {
    match wanted {
        CommandBarMode::EditAddress if on_screen.is_none() => CommandBarMode::NewTab,
        CommandBarMode::AddSplit if on_screen.is_none() || kind == WindowKind::Mini => {
            CommandBarMode::NewTab
        }
        possible => possible,
    }
}

/// The addresses of our own pages mean nothing to anyone.
fn editable_address(ctx: &Context<'_>, tab: TabId) -> Option<String> {
    let url = ctx.state.address(tab)?;
    InternalPage::parse(url)
        .is_none()
        .then(|| address_for_editing(url))
}

pub(super) fn close(ctx: &mut Context<'_>) {
    if put_away(ctx).is_some() && is_blank_mini_window(ctx.window()) {
        // It was opened for an address that never came.
        ctx.run(WindowCommand::Close);
    }
}

/// Takes the bar away and stops what it was waiting for.
pub(super) fn put_away(ctx: &mut Context<'_>) -> Option<CommandBar> {
    asking::stop(ctx);
    let window = ctx.window_mut()?;
    match window.overlay.take() {
        Some(Overlay::CommandBar(bar)) => Some(bar),
        other => {
            window.overlay = other;
            None
        }
    }
}

pub(super) fn is_blank_mini_window(window: Option<&Window>) -> bool {
    window.is_some_and(|window| window.kind == WindowKind::Mini && window.mini_tab.is_none())
}
