//! Where the large pieces of a window go.

use super::metrics::{
    CARD_MIN_WIDTH, CARD_RADIUS, GAP, SIDEBAR_MAX_WIDTH, SIDEBAR_MIN_WIDTH, TOOLBAR_HEIGHT,
    WINDOW_MARGIN,
};
use super::panes::split_card;
use super::{Corner, Divider, Pane};
use crate::geometry::{Rect, Size};
use crate::settings::SidebarSide;
use crate::workspace::SplitAxis;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SidebarMode {
    /// Takes its own room next to the card.
    #[default]
    Docked,
    /// Shown for a moment over the card.
    Floating,
    Hidden,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SidebarState {
    pub mode: SidebarMode,
    /// The width chosen by the user. What is shown may be narrower in a small window.
    pub width: f32,
    pub side: SidebarSide,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SplitState<'a> {
    pub axis: SplitAxis,
    pub ratios: &'a [f32],
}

/// What the layout depends on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WindowState<'a> {
    pub size: Size,
    pub sidebar: SidebarState,
    pub toolbar: bool,
    /// `None` when the active item is a single tab.
    pub split: Option<SplitState<'a>>,
    /// The pane whose page asked to cover the whole window.
    pub fullscreen_pane: Option<usize>,
    /// The width wanted by a panel beside the card, on the side away from the sidebar.
    pub side_panel: Option<f32>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct WindowLayout {
    /// `None` when hidden.
    pub sidebar: Option<Rect>,
    /// Where a floating sidebar rests, known even while it is hidden so that it can slide in.
    pub floating_sidebar: Rect,
    pub toolbar: Option<Rect>,
    /// An editor beside the card, about the page.
    pub side_panel: Option<Rect>,
    pub card: Rect,
    pub card_radius: f32,
    /// The visible panes. Only one when a page covers the window.
    pub panes: Vec<Pane>,
    pub dividers: Vec<Divider>,
}

impl WindowLayout {
    pub fn new(state: &WindowState<'_>) -> Self {
        let window = Rect::new(0.0, 0.0, state.size.width, state.size.height).inset(0.0);
        let frame = window.inset(WINDOW_MARGIN);
        let SidebarState { mode, width, side } = state.sidebar;
        let floating_sidebar = at_side(frame, side, sidebar_width(width, frame.width));
        if let Some(index) = state.fullscreen_pane {
            return Self {
                sidebar: None,
                floating_sidebar,
                toolbar: None,
                side_panel: None,
                card: window,
                card_radius: 0.0,
                panes: vec![Pane {
                    index,
                    rect: window,
                }],
                dividers: Vec::new(),
            };
        }
        let docked = at_side(
            frame,
            side,
            sidebar_width(width, frame.width - GAP - CARD_MIN_WIDTH),
        );
        let (sidebar, column) = match mode {
            SidebarMode::Docked => (Some(docked), beside(frame, side, docked.width + GAP)),
            SidebarMode::Floating => (Some(floating_sidebar), frame),
            SidebarMode::Hidden => (None, frame),
        };
        let (toolbar, below) = under_toolbar(column, state.toolbar);
        let (side_panel, card) = beside_panel(below, side, state.side_panel);
        let (axis, ratios) = state
            .split
            .map_or((SplitAxis::Row, [1.0].as_slice()), |split| {
                (split.axis, split.ratios)
            });
        let (panes, dividers) = split_card(card, axis, ratios);
        Self {
            sidebar,
            floating_sidebar,
            toolbar,
            side_panel,
            card,
            card_radius: CARD_RADIUS,
            panes,
            dividers,
        }
    }

    /// Where the video of a background tab rests.
    pub fn mini_player(&self, corner: Corner, video: Size) -> Rect {
        corner.place(self.card, video)
    }
}

/// A page floating over the card: large enough to read, small enough to see what is behind.
pub fn preview_card(card: Rect) -> Rect {
    const SHARE: f32 = 0.86;
    const WIDEST: f32 = 1_200.0;
    const VERTICAL_MARGIN: f32 = 28.0;
    let width = (card.width * SHARE).min(WIDEST);
    let margin = VERTICAL_MARGIN.min(card.height * (1.0 - SHARE) / 2.0);
    Rect::new(
        card.x + (card.width - width) / 2.0,
        card.y + margin,
        width,
        card.height - 2.0 * margin,
    )
}

/// The width a sidebar gets when `room` is all there is. Below the minimum, the sidebar keeps its
/// minimum and the card gives way, until there is nothing left to give.
fn sidebar_width(wanted: f32, room: f32) -> f32 {
    let wanted = if wanted.is_finite() {
        wanted
    } else {
        SIDEBAR_MIN_WIDTH
    };
    wanted.min(room).clamp(SIDEBAR_MIN_WIDTH, SIDEBAR_MAX_WIDTH)
}

fn at_side(frame: Rect, side: SidebarSide, width: f32) -> Rect {
    let width = width.min(frame.width);
    let x = match side {
        SidebarSide::Left => frame.x,
        SidebarSide::Right => frame.right() - width,
    };
    Rect { x, width, ..frame }
}

/// What remains of `frame` once `taken` is removed from one side.
fn beside(frame: Rect, side: SidebarSide, taken: f32) -> Rect {
    let taken = taken.min(frame.width);
    let x = match side {
        SidebarSide::Left => frame.x + taken,
        SidebarSide::Right => frame.x,
    };
    Rect {
        x,
        width: frame.width - taken,
        ..frame
    }
}

/// Splits the room of the card with a panel. In a small window both get narrower, and the panel
/// never takes more than half.
fn beside_panel(column: Rect, sidebar: SidebarSide, wanted: Option<f32>) -> (Option<Rect>, Rect) {
    let Some(wanted) = wanted else {
        return (None, column);
    };
    let room = (column.width - GAP).max(0.0);
    let width = wanted.min((room - CARD_MIN_WIDTH).max(room / 2.0));
    let side = match sidebar {
        SidebarSide::Left => SidebarSide::Right,
        SidebarSide::Right => SidebarSide::Left,
    };
    (
        Some(at_side(column, side, width)),
        beside(column, side, width + GAP),
    )
}

fn under_toolbar(column: Rect, shown: bool) -> (Option<Rect>, Rect) {
    if !shown {
        return (None, column);
    }
    let height = TOOLBAR_HEIGHT.min(column.height);
    let taken = (height + GAP).min(column.height);
    let toolbar = Rect { height, ..column };
    let card = Rect {
        y: column.y + taken,
        height: column.height - taken,
        ..column
    };
    (Some(toolbar), card)
}

#[cfg(test)]
mod tests;
