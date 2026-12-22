//! When the mini player appears and goes by itself.

use super::{MiniPlayer, USUAL_WIDTH};
use crate::core::Context;
use crate::state::{LivePage, State, WindowKind};
use solstice_domain::ids::{TabId, WindowId};
use solstice_domain::layout::Corner;

/// Keeps the player in step with what is on screen. `left` lists the tabs that were in a window
/// before the event and are not any more, with that window.
pub(crate) fn follow(ctx: &mut Context<'_>, left: &[(TabId, WindowId)]) {
    let state = &mut *ctx.state;
    if state
        .mini_player
        .is_some_and(|player| !is_useful(state, player.tab))
    {
        state.mini_player = None;
    }
    // One that left for the player on purpose is where the user wants it.
    let followed = state.mini_player.map(|player| player.tab);
    let mut left = left.iter().filter(|(tab, _)| Some(*tab) != followed);
    let playing = left.find(|(tab, _)| state.page(*tab).is_some_and(shows_video));
    if let Some((tab, window)) = playing
        && state.settings.auto_mini_player
    {
        put(state, *tab, *window);
    } else if let Some(player) = state.mini_player
        && !state.windows.contains_key(&player.window)
    {
        put(state, player.tab, player.window);
    }
}

/// Shows a tab in the player, in `window` or, if it closed, in the last one of the same kind.
pub(super) fn put(state: &mut State, tab: TabId, window: WindowId) {
    let is_private = state.page(tab).is_some_and(LivePage::is_private);
    let kind = if is_private {
        WindowKind::Private
    } else {
        WindowKind::Main
    };
    let fits = |id: &WindowId| state.window(*id).is_some_and(|window| window.kind == kind);
    let window = Some(window)
        .filter(fits)
        .or_else(|| state.focus_order.iter().copied().find(fits));
    let previous = state.mini_player;
    state.mini_player = window.map(|window| MiniPlayer {
        tab,
        window,
        corner: previous.map_or(Corner::default(), |player| player.corner),
        width: previous.map_or(USUAL_WIDTH, |player| player.width),
    });
}

fn shows_video(live: &LivePage) -> bool {
    let media = live.page.media.as_ref();
    media.is_some_and(|media| media.has_video && media.playing)
}

/// Whether a tab still has a video to follow, and is not there to show it itself.
fn is_useful(state: &State, tab: TabId) -> bool {
    let has_video = state.page(tab).is_some_and(|live| {
        let is_paused = live.paused && live.page.media.is_some();
        shows_video(live) || is_paused
    });
    has_video && state.shown_in(tab).is_none()
}
