//! Windows of the system, clocks of this computer.

use super::Signal;
use super::graphics::Graphics;
use super::guest::Guest;
use super::window::{DesktopWindow, Presence, create};
use crate::host::{Host, HostError, Painted, System, SystemClock, WindowInput};
use solstice_application::effect::WindowRequest;
use solstice_application::ports::system::{AskId, FileDialog, FileDialogs, WindowPlacement};
use solstice_application::state::WindowKind;
use solstice_domain::ids::WindowId;
use solstice_domain::time::Timestamp;
use solstice_platform::{Invitation, SystemDialogs, WindowControls as _, utc_offset_minutes};
use solstice_render::Pictures;
use solstice_ui::accesskit::TreeUpdate;
use solstice_ui::input::Cursor;
use solstice_ui::scene::Scene;
use solstice_ui::{Fonts, TextInputArea, Time};
use std::cell::RefCell;
use std::collections::{BTreeMap, VecDeque};
use std::rc::Rc;
use std::sync::Arc;
use winit::event_loop::{ActiveEventLoop, EventLoopProxy};
use winit::window::Fullscreen;

/// Everything that lives as long as the program, whatever the event being handled.
#[derive(Debug)]
pub(super) struct Desktop {
    pub(super) clock: SystemClock,
    pub(super) windows: BTreeMap<WindowId, DesktopWindow>,
    /// What to tell the loop once it is done with the current event.
    pub(super) news: VecDeque<(WindowId, WindowInput)>,
    pub(super) has_quit: bool,
    pub(super) guest: Guest,
    invitation: Invitation,
    system: System,
    dialogs: Dialogs,
    graphics: Option<Graphics>,
    pub(super) signals: EventLoopProxy<Signal>,
    icon: Option<Vec<u8>>,
}

/// Dialogs open over the window in use.
#[derive(Clone, Debug)]
pub(crate) struct Dialogs(pub(crate) Rc<RefCell<SystemDialogs>>);

impl FileDialogs for Dialogs {
    fn show(&mut self, ask: AskId, dialog: FileDialog) {
        self.0.borrow_mut().show(ask, dialog);
    }
}

impl Desktop {
    pub(super) fn new(
        clock: SystemClock,
        system: System,
        dialogs: Dialogs,
        signals: EventLoopProxy<Signal>,
        icon: Option<Vec<u8>>,
        invitation: Invitation,
    ) -> Self {
        Self {
            clock,
            windows: BTreeMap::new(),
            news: VecDeque::new(),
            has_quit: false,
            guest: Guest::default(),
            invitation,
            system,
            dialogs,
            graphics: None,
            signals,
            icon,
        }
    }

    pub(super) const fn on<'a>(&'a mut self, event_loop: &'a ActiveEventLoop) -> Stage<'a> {
        Stage {
            desktop: self,
            event_loop,
        }
    }

    pub(super) fn find(&self, window: winit::window::WindowId) -> Option<WindowId> {
        let mut windows = self.windows.iter();
        windows
            .find(|(_, native)| native.window.id() == window)
            .map(|(id, _)| *id)
    }

    /// The window the user is in owns the next dialogs.
    pub(super) fn focused(&self, id: WindowId) {
        let window = self.windows.get(&id);
        let window = window.map(|native| Arc::clone(&native.window));
        self.dialogs.0.borrow_mut().attach_to(window);
    }
}

/// The desktop during an event: windows can only be opened then.
#[derive(Debug)]
pub(super) struct Stage<'a> {
    desktop: &'a mut Desktop,
    event_loop: &'a ActiveEventLoop,
}

impl Stage<'_> {
    fn open(
        &mut self,
        id: WindowId,
        kind: WindowKind,
        placement: Option<WindowPlacement>,
    ) -> Result<(), HostError> {
        let desktop = &mut *self.desktop;
        let icon = desktop.icon.as_deref();
        let invitation = desktop.invitation.take();
        let window = create(
            self.event_loop,
            kind,
            placement,
            icon,
            invitation.as_deref(),
        )
        .map_err(|error| HostError::Window(error.to_string()))?;
        let surface = if let Some(graphics) = &desktop.graphics {
            graphics.surface(&window)?
        } else {
            let display = self.event_loop.owned_display_handle();
            let (graphics, surface) = Graphics::open(display, &window)?;
            desktop.graphics = Some(graphics);
            surface
        };
        let signals = &desktop.signals;
        let mut window =
            DesktopWindow::new(self.event_loop, id, window, surface, placement, signals);
        window.resized();
        // Not every system tells the size a window starts with.
        let (size, scale) = window.size();
        let resized = WindowInput::Resized { size, scale };
        desktop.news.push_back((id, resized));
        desktop.news.push_back((id, window.refresh()));
        desktop.windows.insert(id, window);
        Ok(())
    }

    /// Another device takes over; what was on the old one is lost.
    fn replace_graphics(&mut self) -> Result<(), HostError> {
        let desktop = &mut *self.desktop;
        let mut windows = desktop.windows.values_mut();
        let Some(first) = windows.next() else {
            desktop.graphics = None;
            return Ok(());
        };
        let display = self.event_loop.owned_display_handle();
        let (graphics, surface) = Graphics::open(display, &first.window)?;
        first.surface = surface;
        for window in windows {
            window.surface = graphics.surface(&window.window)?;
        }
        desktop.graphics = Some(graphics);
        Ok(())
    }

    /// To call when a window has something to show.
    fn show(&mut self, id: WindowId) {
        if let Some(native) = self.desktop.windows.get_mut(&id)
            && native.presence == Presence::Hidden
        {
            native.presence = Presence::Ready;
            self.show_in_order();
        }
    }

    /// Windows that have their first picture appear in the order in which they were asked for, and
    /// each comes to the front. At the start, a link opened from another application would
    /// otherwise be covered by the window of the last time, which takes longer to draw.
    fn show_in_order(&mut self) {
        let windows = self.desktop.windows.values_mut();
        windows
            .take_while(|window| window.presence != Presence::Hidden)
            .for_each(DesktopWindow::reveal);
    }

    fn start_again(&mut self) -> Painted {
        match self.replace_graphics() {
            Ok(()) => Painted::Reset,
            Err(error) => {
                tracing::error!(%error, "the graphics device is lost; trying again soon");
                Painted::Later
            }
        }
    }
}

impl Host for Stage<'_> {
    fn now(&self) -> Timestamp {
        SystemClock::now()
    }

    fn time(&self) -> Time {
        self.desktop.clock.time()
    }

    fn utc_offset_minutes(&self) -> i32 {
        utc_offset_minutes(self.now())
    }

    fn system(&mut self) -> &mut System {
        &mut self.desktop.system
    }

    fn window(&mut self, id: WindowId, request: WindowRequest) -> Result<(), HostError> {
        if let WindowRequest::Open { kind, placement } = request {
            return self.open(id, kind, placement);
        }
        if matches!(request, WindowRequest::Close) {
            self.desktop.dialogs.0.borrow_mut().attach_to(None);
            self.desktop.windows.remove(&id);
            self.show_in_order();
            return Ok(());
        }
        let Some(native) = self.desktop.windows.get(&id) else {
            return Ok(());
        };
        let window = &native.window;
        match request {
            WindowRequest::Focus => {
                window.set_minimized(false);
                window.focus_window();
                let invitation = self.desktop.invitation.take();
                self.desktop.guest.bring_forward(window, invitation);
            }
            WindowRequest::SetTitle(title) => window.set_title(&title),
            WindowRequest::Minimize => window.set_minimized(true),
            WindowRequest::ToggleMaximized => window.toggle_maximized(),
            WindowRequest::SetFullscreen(fullscreen) => {
                window.set_fullscreen(fullscreen.then_some(Fullscreen::Borderless(None)));
            }
            WindowRequest::StartMoving => window.start_moving(),
            // Done above, and by the loop itself.
            WindowRequest::Open { .. } | WindowRequest::Close | WindowRequest::MoveKeyboard(_) => {}
        }
        Ok(())
    }

    fn request_frame(&mut self, id: WindowId) {
        if let Some(native) = self.desktop.windows.get(&id) {
            native.window.request_redraw();
        }
    }

    fn show_cursor(&mut self, id: WindowId, cursor: Cursor) {
        if let Some(native) = self.desktop.windows.get_mut(&id) {
            native.show_cursor(cursor);
        }
    }

    fn set_text_area(&mut self, id: WindowId, area: Option<TextInputArea>) {
        let Some(native) = self.desktop.windows.get(&id) else {
            return;
        };
        if let Some(area) = area {
            let purpose = if area.password {
                winit::window::ImePurpose::Password
            } else {
                winit::window::ImePurpose::Normal
            };
            native.window.set_ime_purpose(purpose);
        }
        native.window.set_text_area(area.map(|area| area.caret));
    }

    fn show_system_buttons(&mut self, id: WindowId, shown: bool) {
        if let Some(native) = self.desktop.windows.get(&id) {
            native.window.show_traffic_lights(shown);
        }
    }

    fn publish(&mut self, id: WindowId, describe: &mut dyn FnMut() -> TreeUpdate) {
        if let Some(native) = self.desktop.windows.get_mut(&id) {
            native.bridge.update(describe);
        }
    }

    fn pictures(&mut self) -> Option<&mut Pictures> {
        self.desktop.graphics.as_mut().map(Graphics::pictures)
    }

    fn paint(&mut self, id: WindowId, scene: &Scene, fonts: &Fonts) -> Painted {
        let desktop = &mut *self.desktop;
        let (Some(graphics), Some(native)) = (&mut desktop.graphics, desktop.windows.get_mut(&id))
        else {
            return Painted::Later;
        };
        if graphics.is_lost() {
            return self.start_again();
        }
        let frame = match graphics.frame(&mut native.surface) {
            Ok(Some(frame)) => frame,
            Ok(None) => {
                // macOS gives nothing to draw on to a window that is not on screen: one waiting
                // for its first picture to appear would wait for ever.
                self.show(id);
                return Painted::Later;
            }
            Err(error) => {
                tracing::warn!(%error, "a window has nothing to draw on");
                return self.start_again();
            }
        };
        native.window.pre_present_notify();
        let scale = native.window.scale_factor() as f32;
        match graphics.draw(frame, scene, scale, fonts) {
            Ok(()) => {
                self.show(id);
                if let Some(native) = self.desktop.windows.get(&id) {
                    native.place_buttons();
                }
                Painted::Shown
            }
            Err(error) => {
                tracing::warn!(%error, "a frame was not drawn");
                Painted::Later
            }
        }
    }

    fn quit(&mut self) {
        self.desktop.has_quit = true;
    }
}
