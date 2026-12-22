//! What a row does when it is chosen.

use super::opening::{is_blank_mini_window, put_away};
use crate::core::Context;
use crate::effect::SystemRequest;
use crate::features::library::LibraryCommand;
use crate::features::spaces::SpaceCommand;
use crate::features::toasts::Message;
use crate::features::windows::{self, WindowCommand};
use crate::features::{actions, splits, tabs};
use crate::state::{Window, WindowKind};
use solstice_domain::ids::{TabId, WindowId};
use solstice_domain::omnibox::SuggestionTarget;
use solstice_domain::page::Disposition;
use solstice_domain::web_address::{Frame, NavigationVerdict, navigation_verdict};
use solstice_domain::workspace::{SplitAxis, SplitSide};

pub(super) fn submit(ctx: &mut Context<'_>, index: Option<usize>, disposition: Disposition) {
    let bar = ctx.window().and_then(Window::command_bar);
    let row = bar.and_then(|bar| bar.suggestions.get(index.unwrap_or(bar.selected)));
    let Some(chosen) = row.map(|row| row.target.clone()) else {
        return;
    };
    let target = put_away(ctx).and_then(|bar| bar.target);
    let beside = match disposition {
        Disposition::Split => target.or_else(|| shown_tab(ctx)),
        _ => None,
    };
    match chosen {
        SuggestionTarget::Navigate { url }
        | SuggestionTarget::Search { url, .. }
        | SuggestionTarget::History { url } => go_to(ctx, &url, disposition, beside),
        SuggestionTarget::Tab { tab, .. } => match beside {
            Some(beside) => split(ctx, beside, tab),
            None => show_tab(ctx, tab),
        },
        SuggestionTarget::Archived { tab, .. } => {
            enter_main_window(ctx);
            ctx.run(LibraryCommand::Restore(tab));
        }
        SuggestionTarget::Space { space } => {
            enter_main_window(ctx);
            ctx.run(SpaceCommand::Switch(space));
        }
        SuggestionTarget::Action { id } => actions::run(ctx, id),
        SuggestionTarget::Calculation { result } => {
            ctx.copy(result);
            ctx.say(Message::TextCopied);
        }
    }
}

fn shown_tab(ctx: &Context<'_>) -> Option<TabId> {
    ctx.state.active_tab(ctx.window()?)
}

fn go_to(ctx: &mut Context<'_>, url: &str, disposition: Disposition, beside: Option<TabId>) {
    if navigation_verdict(url, None, Frame::Main) == NavigationVerdict::External {
        ctx.system(SystemRequest::OpenAddress(url.to_owned()));
        return;
    }
    if let Some(beside) = beside {
        if let Some(tab) = tabs::open(ctx, url, Disposition::BackgroundTab) {
            split(ctx, beside, tab);
        }
        return;
    }
    let disposition = match disposition {
        Disposition::Split => Disposition::NewTab,
        // The page a mini window was opened for.
        Disposition::NewTab if is_blank_mini_window(ctx.window()) => Disposition::Current,
        other => other,
    };
    tabs::open(ctx, url, disposition);
}

/// Puts a tab at the end of the row where `beside` is.
fn split(ctx: &mut Context<'_>, beside: TabId, tab: TabId) {
    let workspace = ctx.workspace();
    let side = match workspace.split_of(beside).map(|split| split.axis) {
        Some(SplitAxis::Column) => SplitSide::Bottom,
        Some(SplitAxis::Row) | None => SplitSide::Right,
    };
    let target = workspace.row_of(beside);
    // The pane that comes may be a copy of the tab. Without room for it, the tab shows alone.
    if !splits::join(ctx, target, tab, side) {
        tabs::activate_tab(ctx, tab);
    }
}

/// Goes where the tab is: a page can only be in one window.
fn show_tab(ctx: &mut Context<'_>, tab: TabId) {
    match ctx.state.shown_in(tab) {
        Some(window) if window != ctx.window => enter(ctx, window),
        _ => enter_main_window(ctx),
    }
    tabs::activate_tab(ctx, tab);
}

/// Spaces and their tabs do not fit in a mini window: goes on in a main one.
fn enter_main_window(ctx: &mut Context<'_>) {
    if ctx
        .window()
        .is_none_or(|window| window.kind != WindowKind::Mini)
    {
        return;
    }
    let is_main = |id: &WindowId| {
        let window = ctx.state.window(*id);
        window.is_some_and(|window| window.kind == WindowKind::Main)
    };
    let main = ctx.state.focus_order.iter().copied().find(is_main);
    let mini = ctx.window;
    let main = main.unwrap_or_else(|| windows::open(ctx, WindowKind::Main));
    ctx.window = mini;
    enter(ctx, main);
}

/// Goes on in another window, and brings it to the front.
fn enter(ctx: &mut Context<'_>, window: WindowId) {
    if is_blank_mini_window(ctx.window()) {
        ctx.run(WindowCommand::Close);
    }
    ctx.window = window;
    ctx.run(WindowCommand::Focus(window));
}
