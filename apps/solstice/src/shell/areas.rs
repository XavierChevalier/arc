//! The keyboard goes from one part of a window to another: its panes, its sidebar, its toolbar.

use super::Shell;
use super::view::WindowView;
use crate::host::Host;
use solstice_application::State;
use solstice_application::effect::KeyboardMove;
use solstice_application::event::Event;
use solstice_application::features::sidebar::SidebarCommand;
use solstice_application::features::splits::SplitCommand;
use solstice_application::ports::engine::EngineRequest;
use solstice_application::state::{Window, WindowKind};
use solstice_domain::ids::{TabId, WindowId};
use solstice_ui::FocusMove;
use solstice_views::{PANE_KEY, ROWS_KEY, SIDEBAR_KEY, TOOLBAR_KEY, VACANT_KEY};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Area {
    Pane(TabId),
    /// In place of the panes, when no tab is open.
    Vacant,
    Sidebar,
    Toolbar,
}

impl Shell {
    /// To the next part that can take the keyboard. A hidden sidebar comes for that.
    pub(super) fn move_keyboard(&mut self, host: &mut dyn Host, id: WindowId, way: KeyboardMove) {
        let state = self.core.state();
        let (Some(window), Some(view)) = (state.window(id), self.windows.get(&id)) else {
            return;
        };
        let areas = areas(state, window);
        let hides_sidebar = state.layout(window).sidebar.is_none();
        let here = areas.iter().position(|area| area.has_keyboard(view));
        let count = areas.len();
        let others = (1..=count).map(|steps| match way {
            KeyboardMove::Next => here.map_or(steps - 1, |here| here + steps) % count,
            KeyboardMove::Previous => (here.unwrap_or(0) + count - steps) % count,
        });
        for area in others.map(|position| areas[position]) {
            if area == Area::Sidebar && hides_sidebar {
                if let Some(view) = self.windows.get_mut(&id) {
                    view.awaited = Some(area);
                }
                self.run(host, id, vec![SidebarCommand::Peek(true).into()]);
                return;
            }
            if self.enter(host, id, area) {
                return;
            }
        }
    }

    /// The part of the window the keyboard waits for may have come with the last frame.
    pub(super) fn enter_awaited(&mut self, host: &mut dyn Host, id: WindowId) {
        let view = self.windows.get_mut(&id);
        if let Some(area) = view.and_then(|view| view.awaited.take()) {
            self.enter(host, id, area);
        }
    }

    fn enter(&mut self, host: &mut dyn Host, id: WindowId, area: Area) -> bool {
        let Some(view) = self.windows.get_mut(&id) else {
            return false;
        };
        let mut response = match area {
            Area::Pane(tab) => view.ui.enter((PANE_KEY, tab.0)),
            Area::Vacant => view.ui.enter(VACANT_KEY),
            Area::Sidebar => view.ui.enter(ROWS_KEY),
            Area::Toolbar => view.ui.enter(TOOLBAR_KEY),
        };
        if area == Area::Sidebar && !response.consumed {
            response = view.ui.enter(SIDEBAR_KEY);
        }
        let has_entered = self.follow(host, id, response);
        if let Area::Pane(tab) = area
            && has_entered
        {
            // Pages of the browser itself do not tell the core that they have the keyboard.
            let focus = SplitCommand::FocusPane(tab);
            self.dispatch(host, Event::Command(id, focus.into()));
        }
        has_entered
    }

    /// The Tab key went out of a page: it goes on in what is around.
    pub(super) fn leave_page(&mut self, host: &mut dyn Host, tab: TabId, backwards: bool) {
        let mut views = self.windows.iter_mut();
        let around = views.find(|(_, view)| view.ui.focused_surface() == Some(tab.0));
        let Some((id, view)) = around else {
            return;
        };
        let id = *id;
        let response = view.ui.move_focus(if backwards {
            FocusMove::Previous
        } else {
            FocusMove::Next
        });
        let stays = view.ui.focused_surface() == Some(tab.0);
        self.follow(host, id, response);
        if stays {
            // Nothing else takes the keyboard, as in full screen: the page starts again.
            let focused = true;
            self.engine.request(EngineRequest::Focus { tab, focused });
        }
        self.settle(host);
    }
}

impl Area {
    fn has_keyboard(self, view: &WindowView) -> bool {
        match self {
            Self::Pane(tab) => view.ui.holds_focus((PANE_KEY, tab.0)),
            Self::Vacant => view.ui.holds_focus(VACANT_KEY),
            Self::Sidebar => view.ui.holds_focus(SIDEBAR_KEY),
            Self::Toolbar => view.ui.holds_focus(TOOLBAR_KEY),
        }
    }
}

fn areas(state: &State, window: &Window) -> Vec<Area> {
    if let Some(tab) = window.covering_tab {
        return vec![Area::Pane(tab)];
    }
    let mut areas = match &window.preview {
        // It floats above the panes.
        Some(preview) => vec![Area::Pane(preview.tab)],
        None => state
            .active_panes(window)
            .into_iter()
            .map(Area::Pane)
            .collect(),
    };
    if areas.is_empty() {
        areas.push(Area::Vacant);
    }
    if window.kind != WindowKind::Mini {
        areas.push(Area::Sidebar);
    }
    if state.layout(window).toolbar.is_some() {
        areas.push(Area::Toolbar);
    }
    areas
}
