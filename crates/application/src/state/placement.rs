//! Which page is where. The interface and the engine must agree on it: both ask here.

use super::{State, Window, WindowKind};
use solstice_domain::geometry::{Rect, Size};
use solstice_domain::ids::{TabId, WindowId};
use solstice_domain::layout::{
    SidebarMode, SidebarState, SplitState, WindowLayout, WindowState, preview_card,
};
use std::collections::BTreeMap;

/// Where a page is drawn. A page can only be in one place at a time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placement {
    pub window: WindowId,
    pub rect: Rect,
    pub scale: f32,
    /// In the mini player: only its video shows.
    pub video_only: bool,
}

const TWEAK_EDITOR_WIDTH: f32 = 312.0;
/// Width over height of a video that did not tell.
const USUAL_VIDEO: f32 = 16.0 / 9.0;

impl State {
    pub fn layout(&self, window: &Window) -> WindowLayout {
        let panes = self.active_panes(window);
        let covering = window
            .covering_tab
            .and_then(|tab| panes.iter().position(|pane| *pane == tab));
        let is_mini = window.kind == WindowKind::Mini;
        let mode = match (is_mini, window.sidebar.docked, window.sidebar.peeking) {
            (true, ..) | (false, false, false) => SidebarMode::Hidden,
            (false, true, _) => SidebarMode::Docked,
            (false, false, true) => SidebarMode::Floating,
        };
        WindowLayout::new(&WindowState {
            size: window.size,
            sidebar: SidebarState {
                mode,
                width: window.sidebar.width,
                side: self.settings.sidebar_side,
            },
            toolbar: is_mini || self.settings.show_toolbar,
            split: self.active_split(window).map(|split| SplitState {
                axis: split.axis,
                ratios: &split.ratios,
            }),
            fullscreen_pane: covering,
            side_panel: self.tweak_editor(window).map(|_| TWEAK_EDITOR_WIDTH),
        })
    }

    pub fn preview_rect(&self, window: &Window) -> Rect {
        preview_card(self.layout(window).card)
    }

    pub fn mini_player_rect(&self) -> Option<Rect> {
        let player = self.mini_player.as_ref()?;
        let window = self.window(player.window)?;
        let ratio = self
            .page(player.tab)
            .and_then(|page| page.page.media.as_ref()?.aspect_ratio)
            .filter(|ratio| ratio.is_finite() && *ratio > 0.0)
            .unwrap_or(USUAL_VIDEO);
        let video = Size::new(player.width, player.width / ratio);
        Some(self.layout(window).mini_player(player.corner, video))
    }

    /// Every page on screen. When two windows show the same tab, the one used last has it.
    pub fn placements(&self) -> BTreeMap<TabId, Placement> {
        let mut placements = BTreeMap::new();
        for window in self.windows_by_use() {
            for (tab, rect) in self.pages_in(window) {
                placements.entry(tab).or_insert(Placement {
                    window: window.id,
                    rect,
                    scale: window.scale,
                    video_only: false,
                });
            }
        }
        if let (Some(player), Some(rect)) = (&self.mini_player, self.mini_player_rect())
            && let Some(window) = self.window(player.window)
        {
            placements.entry(player.tab).or_insert(Placement {
                window: window.id,
                rect,
                scale: window.scale,
                video_only: true,
            });
        }
        placements
    }

    /// The window that really shows a tab.
    pub fn shown_in(&self, tab: TabId) -> Option<WindowId> {
        self.windows_by_use()
            .find(|window| self.pages_in(window).iter().any(|(shown, _)| *shown == tab))
            .map(|window| window.id)
    }

    fn pages_in(&self, window: &Window) -> Vec<(TabId, Rect)> {
        let layout = self.layout(window);
        let tabs = self.active_panes(window);
        let mut pages: Vec<_> = layout
            .panes
            .iter()
            .filter_map(|pane| Some((*tabs.get(pane.index)?, pane.rect)))
            .collect();
        if let Some(preview) = &window.preview {
            pages.push((preview.tab, preview_card(layout.card)));
        }
        pages
    }

    fn windows_by_use(&self) -> impl Iterator<Item = &Window> {
        self.focus_order.iter().filter_map(|id| self.window(*id))
    }
}
