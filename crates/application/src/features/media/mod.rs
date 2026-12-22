//! The mini player, which keeps the video of a background tab in sight, and the sound of tabs.

use crate::core::Context;
use crate::ports::engine::EngineEvent;
use solstice_domain::geometry::{Point, Rect};
use solstice_domain::ids::{TabId, WindowId};
use solstice_domain::layout::Corner;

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
    let _ = (ctx, command);
}

pub(crate) fn on_engine(ctx: &mut Context<'_>, fact: &EngineEvent) {
    let _ = (ctx, fact);
}
