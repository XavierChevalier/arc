//! A window of the system, and what winit does not remember about it.

use super::Signal;
use crate::host::WindowInput;
use solstice_application::ports::system::WindowPlacement;
use solstice_application::state::WindowKind;
use solstice_domain::geometry::Size;
use solstice_domain::ids::WindowId;
use solstice_platform::{
    AccessibilityBridge, InputTranslator, PlacementTracker, WindowControls as _, WindowEdge,
    WindowOptions, create_window,
};
use solstice_render::WindowSurface;
use solstice_ui::input::{Cursor, Input};
use solstice_ui::{Time, geometry};
use std::mem;
use std::sync::Arc;
use winit::event::{ElementState, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoopProxy};
use winit::window::Window;

/// Below this, the sidebar and a page no longer fit.
const SMALLEST: Size = Size::new(480.0, 320.0);
/// A window rests when it has not moved for this long, in milliseconds.
const REST: f64 = 400.0;
/// How often to look whether a minimized window is back, in milliseconds.
const GLANCE: f64 = 1_000.0;
/// Pictures per thousand seconds of a screen that does not tell.
const USUAL_RATE: u32 = 60_000;

const fn usual_size(kind: WindowKind) -> Size {
    match kind {
        WindowKind::Main | WindowKind::Private => Size::new(1_280.0, 820.0),
        WindowKind::Mini => Size::new(760.0, 620.0),
    }
}

/// What to do with an event.
pub(super) enum Verdict {
    /// For the interface, or for a page.
    Input(Input),
    /// The window took care of it.
    Done,
}

/// A window appears with its first picture rather than empty.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Presence {
    Hidden,
    /// It has its picture, and waits for the windows before it.
    Ready,
    Shown,
}

#[derive(Debug)]
pub(super) struct DesktopWindow {
    pub(super) window: Arc<Window>,
    pub(super) surface: WindowSurface,
    pub(super) bridge: AccessibilityBridge,
    pub(super) translator: InputTranslator,
    placements: PlacementTracker,
    /// When to report where the window is, if it moved.
    pub(super) rests_at: Option<Time>,
    /// The border under the pointer.
    edge: Option<WindowEdge>,
    /// The shape the interface wants.
    cursor: Cursor,
    is_pressed: bool,
    pub(super) presence: Presence,
    starts_maximized: bool,
    /// The loop was told that it is out of sight because it is minimized.
    is_put_away: bool,
}

/// A window of the system without anything to draw on yet.
pub(super) fn create(
    event_loop: &ActiveEventLoop,
    kind: WindowKind,
    placement: Option<WindowPlacement>,
    icon: Option<&[u8]>,
    invitation: Option<&str>,
) -> Result<Arc<Window>, solstice_application::ports::system::SystemError> {
    let options = WindowOptions {
        title: "Solstice",
        placement,
        size: usual_size(kind),
        min_size: SMALLEST,
        icon,
        dark: None,
        invitation,
    };
    create_window(event_loop, &options).map(Arc::new)
}

impl DesktopWindow {
    pub(super) fn new(
        event_loop: &ActiveEventLoop,
        id: WindowId,
        window: Arc<Window>,
        surface: WindowSurface,
        placement: Option<WindowPlacement>,
        signals: &EventLoopProxy<Signal>,
    ) -> Self {
        let signals = signals.clone();
        let bridge = AccessibilityBridge::new(event_loop, &window, move |request| {
            // The loop only ends with the application.
            let _ = signals.send_event(Signal::Accessibility(id, request));
        });
        Self {
            translator: InputTranslator::new(window.scale_factor()),
            window,
            surface,
            bridge,
            placements: PlacementTracker::default(),
            rests_at: None,
            edge: None,
            cursor: Cursor::Default,
            is_pressed: false,
            presence: Presence::Hidden,
            starts_maximized: placement.is_some_and(|placement| placement.maximized),
            is_put_away: false,
        }
    }

    /// Logical pixels, and how many physical ones each is worth.
    pub(super) fn size(&self) -> (Size, f32) {
        let scale = self.window.scale_factor();
        let size = self.window.inner_size().to_logical(scale);
        (Size::new(size.width, size.height), scale as f32)
    }

    /// The system gave it another size.
    pub(super) fn resized(&mut self) {
        self.surface.resize(self.window.inner_size().into());
        self.place_buttons();
    }

    /// The buttons that macOS draws belong in our sidebar.
    pub(super) fn place_buttons(&self) {
        let margin = solstice_domain::layout::WINDOW_MARGIN * 2.0;
        self.window
            .place_traffic_lights(geometry::Point::new(margin, margin));
    }

    pub(super) fn reveal(&mut self) {
        if self.presence != Presence::Shown {
            self.presence = Presence::Shown;
            self.window.set_visible(true);
            // Window managers of X11 do not listen to windows that are still hidden.
            if self.starts_maximized && !self.window.is_maximized() {
                self.window.set_maximized(true);
            }
            self.window.focus_window();
        }
    }

    pub(super) fn show_cursor(&mut self, cursor: Cursor) {
        self.cursor = cursor;
        self.apply_cursor();
    }

    fn apply_cursor(&self) {
        let cursor = self.edge.map_or(self.cursor, WindowEdge::cursor);
        self.window.show_cursor(cursor);
    }

    /// Understands an event; `None` when it is not something the user does.
    pub(super) fn hear(&mut self, event: &WindowEvent) -> Option<Verdict> {
        if let WindowEvent::MouseInput {
            state,
            button: MouseButton::Left,
            ..
        } = event
        {
            self.is_pressed = *state == ElementState::Pressed;
            if let Some(edge) = self.edge.filter(|_| self.is_pressed) {
                // The system keeps the button until it is released.
                self.is_pressed = false;
                self.window.start_resizing(edge);
                return Some(Verdict::Done);
            }
        }
        let input = self.translator.translate(event)?;
        match &input {
            Input::PointerMoved(position) => self.look_for_edge(Some(*position)),
            Input::PointerLeft => self.look_for_edge(None),
            _ => {}
        }
        Some(Verdict::Input(input))
    }

    /// Windows that draw their own frame are resized by their borders.
    fn look_for_edge(&mut self, pointer: Option<geometry::Point>) {
        let has_borders = cfg!(target_os = "linux")
            && !self.is_pressed
            && !self.window.is_maximized()
            && self.window.fullscreen().is_none();
        let size = self.size().0;
        let size = geometry::Size::new(size.width, size.height);
        let edge = pointer
            .filter(|_| has_borders)
            .and_then(|pointer| WindowEdge::at(pointer, size));
        if edge != self.edge {
            self.edge = edge;
            self.apply_cursor();
        }
    }

    pub(super) fn moved(&mut self, now: Time) {
        self.rests_at = Some(now + REST);
    }

    /// What there is to say about the window, once it stopped moving.
    pub(super) fn take_news(&mut self, now: Time) -> Vec<WindowInput> {
        if self.rests_at.take_if(|at| *at <= now).is_none() {
            return Vec::new();
        }
        let covered = self.look_whether_minimized(now);
        if covered.is_none() && self.is_put_away {
            return Vec::new();
        }
        let placed = self.placements.observe(&self.window);
        let placed = placed.map(WindowInput::Placed);
        let news = placed.into_iter().chain([self.refresh()]).chain(covered);
        news.collect()
    }

    /// X11 does not tell that a minimized window is out of sight. It only tells that it is back
    /// where the window manager had taken the window off the screen: those of GNOME and Cinnamon
    /// leave it there and stop drawing it. So we look, again and again as long as it is minimized.
    fn look_whether_minimized(&mut self, now: Time) -> Option<WindowInput> {
        let is_minimized = cfg!(target_os = "linux") && self.window.is_minimized() == Some(true);
        if is_minimized {
            self.rests_at = Some(now + GLANCE);
        }
        let was_minimized = mem::replace(&mut self.is_put_away, is_minimized);
        (is_minimized != was_minimized).then_some(WindowInput::Covered(is_minimized))
    }

    /// Something that only happens to a window on the screen: what there is to say when it was
    /// thought to be minimized.
    pub(super) fn came_back(&mut self) -> Option<WindowInput> {
        let was_minimized = mem::take(&mut self.is_put_away);
        was_minimized.then_some(WindowInput::Covered(false))
    }

    /// The rate of the screen it is on. Those in memory, or far away, do not say.
    pub(super) fn refresh(&self) -> WindowInput {
        let monitor = self.window.current_monitor();
        let millihertz = monitor.and_then(|monitor| monitor.refresh_rate_millihertz());
        let hertz = f64::from(millihertz.unwrap_or(USUAL_RATE)) / 1_000.0;
        WindowInput::Refresh { hertz }
    }
}
