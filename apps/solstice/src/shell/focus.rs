//! Who has the keyboard: the interface, or a page. And what the system must know about it.

use super::Shell;
use crate::host::Host;
use solstice_application::State;
use solstice_application::event::{Event, WindowEvent};
use solstice_application::ports::system::Menu;
use solstice_domain::geometry::Point;
use solstice_domain::ids::{TabId, WindowId};
use solstice_platform::page_cursor;
use solstice_ui::TextInputArea;
use solstice_ui::scene::Rect;
use solstice_views::{SIDEBAR_KEY, SURFACE_KEY};

impl Shell {
    /// After a frame: gives the keyboard to the page when nothing of the interface has it, and
    /// follows the user from one page to another.
    pub(super) fn place_focus(&mut self, host: &mut dyn Host, id: WindowId) {
        let state = self.core.state();
        let (Some(view), Some(window)) = (self.windows.get_mut(&id), state.window(id)) else {
            return;
        };
        let is_free = window.overlay.is_none() && window.page_menu.is_none();
        let preview = window.preview.as_ref().map(|preview| preview.tab);
        let wanted = preview
            .or_else(|| state.active_tab(window))
            .filter(|_| is_free);
        let subject = wanted.filter(|tab| view.shows(*tab));
        let has_focus = view.ui.has_focus();
        let in_page = view.ui.focused_surface().map(TabId);
        if has_focus {
            view.offered = None;
        }
        let must_follow = in_page.is_some() && in_page != subject && view.subject != subject;
        let must_offer = !has_focus && view.offered != subject;
        if window.focused {
            view.subject = subject;
        }
        if let Some(tab) = subject
            && (must_follow || must_offer)
        {
            // Once: if the interface refuses, insisting would draw forever.
            view.offered = Some(tab);
            let response = view.ui.focus((SURFACE_KEY, tab.0));
            self.follow(host, id, response);
        } else if wanted.is_some() && subject.is_none() && in_page.is_some() && in_page != wanted {
            // What closed gave the keyboard back to the page beside the one that is still to come.
            // Told as it is, it would pass for a choice of the user.
            let response = view.ui.clear_focus();
            self.follow(host, id, response);
        }
    }

    /// Tells the core where the keyboard goes, and the system what to show around.
    pub(super) fn settle(&mut self, host: &mut dyn Host) {
        self.report_focus(host);
        self.release_switcher_if_closed();
        self.show_menus(host);
        self.show_cursors(host);
        self.publish(host);
        self.show_system_buttons(host);
        self.request_frames(host);
    }

    fn report_focus(&mut self, host: &mut dyn Host) {
        let state = self.core.state();
        let mut changes = Vec::new();
        for (id, view) in &mut self.windows {
            // While the window is in the background, the keyboard will come back where it was.
            let in_use = state.window(*id).is_some_and(|window| window.focused);
            let focused = view.ui.focused_surface().map(TabId);
            if in_use && focused != view.reported_focus {
                view.reported_focus = focused;
                changes.push((*id, WindowEvent::PageFocused(focused)));
            }
        }
        for (id, change) in changes {
            self.dispatch(host, Event::Window(id, change));
        }
        // What was waiting, such as the end of a window that could not be opened.
        self.drain(host);
    }

    fn show_menus(&mut self, host: &mut dyn Host) {
        let Some(bar) = &mut host.system().menu_bar else {
            return;
        };
        let menus: Vec<Menu> = solstice_views::menu_bar(self.core.state());
        if menus != self.menus {
            bar.show(&menus);
            self.menus = menus;
        }
    }

    /// The buttons that macOS draws would lie over the page once the interface leaves their corner.
    fn show_system_buttons(&mut self, host: &mut dyn Host) {
        for (id, view) in &mut self.windows {
            let shown = solstice_views::shows_system_buttons(self.core.state(), *id);
            if shown != view.system_buttons {
                view.system_buttons = shown;
                host.show_system_buttons(*id, shown);
            }
        }
    }

    /// The shape of the pointer, and where text is typed: the page decides over itself.
    fn show_cursors(&mut self, host: &mut dyn Host) {
        for (id, view) in &mut self.windows {
            let hovered = view.ui.hovered_surface().map(TabId);
            let cursor = hovered.map_or(view.cursor, |tab| page_cursor(self.engine.cursor(tab)));
            if cursor != view.shown_cursor {
                view.shown_cursor = cursor;
                host.show_cursor(*id, cursor);
            }
            let in_page = view.ui.focused_surface().map(TabId);
            let area = match in_page {
                Some(tab) => view.placement_of(tab).map(|place| {
                    let caret = self.engine.composition_area(tab);
                    TextInputArea {
                        caret: caret.map_or(place.rect, |caret| Rect {
                            x: place.rect.x + caret.x,
                            y: place.rect.y + caret.y,
                            width: caret.width,
                            height: caret.height,
                        }),
                        password: false,
                    }
                }),
                None => view.text_input,
            };
            if area != view.told_text_area {
                view.told_text_area = area;
                host.set_text_area(*id, area);
            }
        }
    }

    /// Shows the hidden sidebar when the pointer comes to its edge, and hides it when it leaves.
    pub(super) fn peek(&mut self, host: &mut dyn Host, id: WindowId) {
        let Some(view) = self.windows.get(&id) else {
            return;
        };
        // Something being dragged may cross the edge.
        if view.buttons_held > 0 {
            return;
        }
        let pointer = view.pointer.map(|point| Point::new(point.x, point.y));
        // The keyboard is still in there.
        let is_used = view.ui.holds_focus(SIDEBAR_KEY);
        let wanted = wanted_peek(self.core.state(), id, pointer);
        if let Some(shown) = wanted.filter(|shown| *shown || !is_used) {
            let command = solstice_application::features::sidebar::SidebarCommand::Peek(shown);
            self.dispatch(host, Event::Command(id, command.into()));
        }
    }
}

/// Whether to show or to hide the sidebar; `None` when it is fine as it is.
fn wanted_peek(state: &State, id: WindowId, pointer: Option<Point>) -> Option<bool> {
    use solstice_application::state::WindowKind;
    let window = state.window(id)?;
    let is_free = window.kind != WindowKind::Mini
        && !window.sidebar.docked
        && window.sidebar.renaming.is_none()
        && window.covering_tab.is_none();
    if !is_free {
        return None;
    }
    let peek = solstice_domain::layout::SidebarPeek {
        window: window.size,
        side: state.settings.sidebar_side,
        resting: state.layout(window).floating_sidebar,
    };
    let shown = window.sidebar.peeking;
    let wanted = peek.shown(shown, pointer);
    (wanted != shown).then_some(wanted)
}
