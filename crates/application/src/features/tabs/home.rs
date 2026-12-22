//! The address of a tab: the one it returns to, and copies of the one it shows.

use super::workspace_of;
use crate::core::Context;
use crate::features::browsing;
use crate::features::toasts::Message;
use crate::state::State;
use solstice_domain::ids::TabId;
use solstice_domain::web_address::{markdown_link, without_tracking};

pub(super) fn go_back(ctx: &mut Context<'_>, tab: TabId) {
    let home = workspace_of(ctx.state, tab).and_then(|workspace| {
        // A tab of the day has no home, and nothing to do.
        workspace.reset_home(tab).ok()
    });
    if let Some(home) = home {
        browsing::go(ctx, tab, &home);
    }
}

pub(super) fn settle_here(ctx: &mut Context<'_>, tab: TabId) {
    if let Some(url) = ctx.state.address(tab).map(str::to_owned)
        && let Some(workspace) = workspace_of(ctx.state, tab)
    {
        // A tab of the day has no home, and nothing to do.
        let _ = workspace.set_home(tab, url);
    }
}

pub(super) fn copy_address(ctx: &mut Context<'_>, tab: TabId) {
    copy(ctx, tab, str::to_owned);
}

pub(super) fn copy_clean_address(ctx: &mut Context<'_>, tab: TabId) {
    copy(ctx, tab, without_tracking);
}

fn copy(ctx: &mut Context<'_>, tab: TabId, written: impl FnOnce(&str) -> String) {
    if let Some(address) = ctx.state.address(tab).map(written) {
        ctx.copy(address);
        ctx.say(Message::AddressCopied);
    }
}

pub(super) fn copy_markdown(ctx: &mut Context<'_>, tab: TabId) {
    let Some(address) = ctx.state.address(tab).map(without_tracking) else {
        return;
    };
    let link = markdown_link(&title_of(ctx.state, tab), &address);
    ctx.copy(link);
    ctx.say(Message::MarkdownCopied);
}

/// The full title of a page, else the name of its row, else its address.
pub(crate) fn title_of(state: &State, tab: TabId) -> String {
    let of_page = state.page(tab).map(|live| live.title.as_str());
    let known = state
        .workspace_with(tab)
        .and_then(|workspace| workspace.tab(tab));
    of_page
        .filter(|title| !title.trim().is_empty())
        .or_else(|| known.map(solstice_domain::workspace::Tab::display_title))
        .or_else(|| state.address(tab))
        .unwrap_or_default()
        .to_owned()
}
