//! From the state to the screen.

use super::Shell;
use super::view::WindowView;
use crate::host::{Host, Painted};
use solstice_application::Command;
use solstice_application::event::WindowEvent;
use solstice_domain::ids::WindowId;
use solstice_ui::accesskit::TreeUpdate;
use solstice_ui::{Frame, Viewport};

impl Shell {
    /// Draws a window: the host calls it when the display is ready, after
    /// [`Host::request_frame`].
    pub fn draw(&mut self, host: &mut dyn Host, id: WindowId) {
        let Some(view) = self.windows.get_mut(&id) else {
            return;
        };
        view.frame_requested = None;
        view.postponed = None;
        if view.is_covered {
            return;
        }
        if std::mem::take(&mut view.is_unseen) {
            self.tell_core(host, id, WindowEvent::Covered(false));
        }
        // Whatever moved since the frame was asked for shows in it.
        self.tell_move(host, id);
        self.refresh_scene(host, id);
        self.paint(host, id);
        self.settle(host);
    }

    fn refresh_scene(&mut self, host: &mut dyn Host, id: WindowId) {
        let (now, time) = (host.now(), host.time());
        let offset = host.utc_offset_minutes();
        let state = self.core.state();
        let (Some(view), Some(window)) = (self.windows.get_mut(&id), state.window(id)) else {
            return;
        };
        // Its size comes with the first events of the system.
        let is_ready = window.size.width >= 1.0 && window.size.height >= 1.0;
        if !is_ready || !view.is_due(time) {
            return;
        }
        view.ui.set_reduced_motion(state.reduced_motion());
        solstice_views::dress(&mut view.ui, state, id);
        let element = solstice_views::window(state, id, &self.gallery, now, offset);
        let viewport = Viewport::new(window.size.width, window.size.height, window.scale);
        let frame = view.ui.frame(element, viewport, time);
        self.gallery.drawn(id, state, now);
        let (messages, passthrough) = view.take(frame);
        self.pass_to_pages(passthrough);
        self.run(host, id, messages);
        self.enter_awaited(host, id);
        self.place_focus(host, id);
    }

    fn paint(&mut self, host: &mut dyn Host, id: WindowId) {
        let scale = self
            .core
            .state()
            .window(id)
            .map_or(1.0, |window| window.scale);
        let Some(view) = self.windows.get_mut(&id).filter(|view| view.is_unpainted) else {
            return;
        };
        let scene = self.pages.composed(&view.scene, &view.surfaces, scale);
        match host.paint(id, &scene, &self.fonts) {
            Painted::Shown => view.was_drawn(host.time()),
            Painted::Later => view.postpone(host.time()),
            Painted::Reset => self.start_over(),
        }
    }

    /// Every texture is gone, with the graphics device.
    fn start_over(&mut self) {
        tracing::warn!("the graphics device was lost; everything is drawn again");
        self.gallery.clear();
        self.pages.forget_menus();
        self.repaint_pages();
        for view in self.windows.values_mut() {
            view.is_old = true;
            view.is_unpainted = true;
        }
    }

    /// Asks for a frame of each window that has something new to show.
    pub(super) fn request_frames(&mut self, host: &mut dyn Host) {
        let now = host.time();
        for (id, view) in &mut self.windows {
            if view.wants_frame(now) {
                view.frame_requested = Some(now);
                host.request_frame(*id);
            }
        }
    }

    /// Pages of windows nobody sees must not work for nothing, and not every system tells which
    /// windows those are.
    pub(super) fn notice_unseen(&mut self, host: &mut dyn Host) {
        let now = host.time();
        let forgotten = self.windows.iter_mut();
        let forgotten = forgotten.filter(|(_, view)| view.is_forgotten(now));
        let forgotten: Vec<_> = forgotten
            .map(|(id, view)| {
                view.is_unseen = true;
                *id
            })
            .collect();
        for id in forgotten {
            self.tell_core(host, id, WindowEvent::Covered(true));
        }
    }

    /// The interface of a window as assistive technologies see it, without what is in its pages.
    pub fn accessibility_tree(&self, id: WindowId) -> Option<TreeUpdate> {
        let view = self.windows.get(&id)?;
        Some(view.describe())
    }
}

type Messages = (Vec<Command>, Vec<solstice_ui::Passthrough>);

impl WindowView {
    /// Remembers a frame; what it says to others is returned.
    fn take(&mut self, frame: Frame<Command>) -> Messages {
        self.is_old = false;
        self.audience.is_behind = true;
        self.wake = frame.wake;
        self.cursor = frame.cursor;
        self.surfaces = frame.surfaces;
        self.text_input = frame.text_input;
        if self.scene != frame.scene {
            self.scene = frame.scene;
            self.is_unpainted = true;
        }
        (frame.messages, frame.passthrough)
    }
}
