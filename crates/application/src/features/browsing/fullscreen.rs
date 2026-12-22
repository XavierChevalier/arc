//! A page that covers the whole window, usually for a video.

use crate::core::Context;
use crate::effect::{Effect, WindowRequest};
use crate::features::toasts::Message;
use crate::features::windows;
use crate::ports::engine::EngineRequest;
use solstice_domain::ids::{TabId, WindowId};
use solstice_domain::web_address::{display_host, host_of};

/// The page entered or left full screen.
pub(super) fn changed(ctx: &mut Context<'_>, tab: TabId, fullscreen: bool) {
    let window = ctx.state.shown_in(tab);
    match window {
        Some(window) if fullscreen => cover(ctx, window, tab),
        // Nobody sees it, and it would cover what the user looks at next.
        None if fullscreen => ctx.engine(EngineRequest::ExitFullscreen { tab }),
        _ => uncover(ctx, tab),
    }
}

fn cover(ctx: &mut Context<'_>, id: WindowId, tab: TabId) {
    let Some(window) = ctx.state.windows.get_mut(&id) else {
        return;
    };
    window.covering_tab = Some(tab);
    if !window.fullscreen {
        window.fullscreen_for_page = true;
        ctx.effect(Effect::Window(id, WindowRequest::SetFullscreen(true)));
    }
    windows::stand_by(ctx, tab);
    let host = ctx.state.address(tab).and_then(host_of);
    let host = host.map(|host| display_host(&host));
    ctx.say(Message::PageCoversWindow { host });
}

fn uncover(ctx: &mut Context<'_>, tab: TabId) {
    let covered: Vec<_> = ctx
        .state
        .windows
        .values_mut()
        .filter(|window| window.covering_tab == Some(tab))
        .map(|window| {
            window.covering_tab = None;
            let says_so = |message: &Message| matches!(message, Message::PageCoversWindow { .. });
            window.toasts.retain(|toast| !says_so(&toast.message));
            (window.id, std::mem::take(&mut window.fullscreen_for_page))
        })
        .collect();
    for (window, follows_page) in covered {
        if follows_page {
            ctx.effect(Effect::Window(window, WindowRequest::SetFullscreen(false)));
        }
    }
}

/// The user, or the browser, takes the page back to its place.
pub(super) fn leave_page(ctx: &mut Context<'_>, tab: TabId) {
    uncover(ctx, tab);
    if ctx.state.pages.contains_key(&tab) {
        ctx.engine(EngineRequest::ExitFullscreen { tab });
    }
}

/// Same, for whatever covers a window. Tells whether something did.
pub(crate) fn leave(ctx: &mut Context<'_>, window: WindowId) -> bool {
    let covering = ctx
        .state
        .window(window)
        .and_then(|window| window.covering_tab);
    if let Some(tab) = covering {
        leave_page(ctx, tab);
    }
    covering.is_some()
}
