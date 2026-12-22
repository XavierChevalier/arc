//! Geometry of a window: sidebar, content card, split panes, drop targets.
//!
//! Plain functions from sizes and pointer positions to rectangles, in logical pixels with the
//! origin at the top left of the window. The interface draws and animates what they return.

mod card_drop;
mod edge;
mod favorites;
mod metrics;
mod mini_player;
mod panes;
mod sidebar_drop;
mod swipe;
mod window;

pub use card_drop::{CardDrop, card_drop};
pub use edge::SidebarPeek;
pub use favorites::FavoritesGrid;
pub use metrics::*;
pub use mini_player::Corner;
pub use panes::{Divider, Pane, drag_divider, even_ratios, normalized_ratios};
pub use sidebar_drop::{
    FavoritesZone, Indicator, RowKind, SidebarDrop, SidebarRow, SidebarZones, sidebar_drop,
};
pub use swipe::SpaceSwipe;
pub use window::{SidebarMode, SidebarState, SplitState, WindowLayout, WindowState, preview_card};
