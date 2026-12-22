//! The mini player, which keeps the video of a background tab in sight, and the sound of tabs.

mod following;

pub(crate) use following::follow;

use crate::core::Context;
use crate::features::browsing::PageCommand;
use crate::features::{tabs, windows};
use crate::ports::engine::EngineEvent;
use solstice_domain::geometry::{Point, Rect};
use solstice_domain::ids::{TabId, WindowId};
use solstice_domain::layout::{Corner, MINI_PLAYER_MAX, MINI_PLAYER_MIN};

/// Large enough to follow a film, small enough to read beside it.
const USUAL_WIDTH: f32 = 340.0;

#[derive(Clone, Debug, PartialEq)]
pub enum MiniPlayerCommand {
    /// Shows the video of a tab in a corner.
    Show(TabId),
    /// Pauses the video and hides the player.
    Close,
    /// Goes back to the tab.
    Return,
    /// Dropped with this rectangle and speed: rests in the nearest corner.
    Drop { player: Rect, velocity: Point },
    /// Width in logical pixels.
    Resize(f32),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MiniPlayer {
    pub tab: TabId,
    pub window: WindowId,
    pub corner: Corner,
    pub width: f32,
}

pub(crate) fn handle(ctx: &mut Context<'_>, command: MiniPlayerCommand) {
    match command {
        MiniPlayerCommand::Show(tab) => show(ctx, tab),
        MiniPlayerCommand::Close => close(ctx),
        MiniPlayerCommand::Return => {
            if let Some(player) = ctx.state.mini_player.take() {
                windows::stand_by(ctx, player.tab);
                tabs::activate_tab(ctx, player.tab);
            }
        }
        MiniPlayerCommand::Drop { player, velocity } => drop_at(ctx, player, velocity),
        MiniPlayerCommand::Resize(width) => {
            if let Some(player) = &mut ctx.state.mini_player
                && width.is_finite()
            {
                player.width = width.clamp(MINI_PLAYER_MIN.width, MINI_PLAYER_MAX.width);
            }
        }
    }
}

/// A page is in one place at a time: one that is on screen leaves it to the tab used before.
fn show(ctx: &mut Context<'_>, tab: TabId) {
    if ctx.state.workspace_with(tab).is_none() {
        return;
    }
    let Some(live) = ctx.state.pages.get_mut(&tab) else {
        return;
    };
    let Some(media) = live.page.media.as_ref().filter(|media| media.has_video) else {
        return;
    };
    // Shown on purpose: it stays even if nothing plays yet.
    live.paused = !media.playing;
    let wanted_in = ctx.window;
    windows::stand_by(ctx, tab);
    if ctx.state.shown_in(tab).is_some() {
        let window = ctx.window();
        let Some(other) = window.and_then(|window| tabs::used_before(ctx.state, window)) else {
            return windows::raise(ctx);
        };
        tabs::activate_tab(ctx, other);
    }
    following::put(ctx.state, tab, wanted_in);
}

fn close(ctx: &mut Context<'_>) {
    let Some(player) = ctx.state.mini_player.take() else {
        return;
    };
    let media = ctx
        .state
        .page(player.tab)
        .and_then(|live| live.page.media.as_ref());
    if media.is_some_and(|media| media.playing) {
        ctx.run(crate::command::Command::Page(
            player.tab,
            PageCommand::TogglePlayback,
        ));
    }
}

fn drop_at(ctx: &mut Context<'_>, rect: Rect, velocity: Point) {
    let window = ctx.state.mini_player.map(|player| player.window);
    let area = window
        .and_then(|window| ctx.state.window(window))
        .map(|window| ctx.state.layout(window).card);
    if let (Some(player), Some(area)) = (&mut ctx.state.mini_player, area) {
        player.corner = Corner::after_drop(area, rect, velocity);
    }
}

pub(crate) fn on_engine(ctx: &mut Context<'_>, fact: &EngineEvent) {
    match fact {
        EngineEvent::AudibleChanged { tab, audible } => {
            if let Some(live) = ctx.state.pages.get_mut(tab) {
                live.page.audible = *audible;
            }
        }
        EngineEvent::MediaChanged { tab, media } => {
            if let Some(live) = ctx.state.pages.get_mut(tab) {
                live.paused &= media.as_ref().is_some_and(|media| !media.playing);
                live.page.media.clone_from(media);
            }
        }
        _ => {}
    }
}
