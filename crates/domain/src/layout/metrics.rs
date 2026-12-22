//! Sizes shared by the geometry and the interface, from `docs/design.md`.

use crate::geometry::Size;

/// Space between the edge of the window and what it holds.
pub const WINDOW_MARGIN: f32 = 8.0;
/// Space between neighbours: sidebar and card, panes, pebbles.
pub const GAP: f32 = 8.0;
pub const CARD_RADIUS: f32 = 12.0;
pub const CONTROL_RADIUS: f32 = 8.0;

pub const ROW_HEIGHT: f32 = 34.0;
pub const ROW_RADIUS: f32 = 9.0;
/// Width of the ember bar at the leading edge of the selected row.
pub const SELECTION_BAR: f32 = 3.0;
/// How far the content of a folder is pushed in.
pub const FOLDER_INDENT: f32 = 14.0;
/// Diameter of a favourite.
pub const PEBBLE: f32 = 44.0;

pub const TOOLBAR_HEIGHT: f32 = 34.0;

pub const SIDEBAR_WIDTH: f32 = 248.0;
pub const SIDEBAR_MIN_WIDTH: f32 = 184.0;
pub const SIDEBAR_MAX_WIDTH: f32 = 440.0;
/// The sidebar gives way before the page gets narrower than this.
pub const CARD_MIN_WIDTH: f32 = 240.0;

/// No pane gets smaller than this while a divider is dragged.
pub const PANE_MIN: f32 = 160.0;
/// Dividers are easier to grab than they look.
pub const DIVIDER_REACH: f32 = 12.0;

/// Thickness of the line showing where a dragged item will land.
pub const INSERTION_LINE: f32 = 2.0;

pub const MINI_PLAYER_MIN: Size = Size::new(200.0, 112.0);
pub const MINI_PLAYER_MAX: Size = Size::new(420.0, 300.0);
