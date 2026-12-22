//! What the loop needs from the world around it.

mod clock;

pub(crate) use clock::SystemClock;

use solstice_application::effect::WindowRequest;
use solstice_application::ports::engine::WebEngine;
use solstice_application::ports::system::{
    Clipboard, Desktop, Fetcher, FileDialogs, MenuBar, Notifier, SystemEvent, WindowPlacement,
};
use solstice_domain::geometry::Size;
use solstice_domain::ids::{TabId, WindowId};
use solstice_domain::time::Timestamp;
use solstice_engine::{CefEngine, PageDescription, RequestFilter, Telling};
use solstice_platform::AccessibilityRequest;
use solstice_render::Pictures;
use solstice_ui::accesskit::{ActionRequest, NodeId, TreeUpdate};
use solstice_ui::input::{Cursor, Input};
use solstice_ui::scene::Scene;
use solstice_ui::{Fonts, TextInputArea, Time};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::Receiver;

/// Clocks, windows and system services. Windows are named by the identifiers of the core.
pub trait Host {
    /// The date.
    fn now(&self) -> Timestamp;

    /// A clock that never goes back, for animations.
    fn time(&self) -> Time;

    fn utc_offset_minutes(&self) -> i32;

    fn system(&mut self) -> &mut System;

    /// Opens a window, or changes one. Only opening can fail.
    fn window(&mut self, id: WindowId, request: WindowRequest) -> Result<(), HostError>;

    /// Asks for [`Shell::draw`](crate::Shell::draw) at the next refresh of the display.
    fn request_frame(&mut self, id: WindowId);

    fn show_cursor(&mut self, id: WindowId, cursor: Cursor);

    /// Where text is being typed; `None` turns input methods off.
    fn set_text_area(&mut self, id: WindowId, area: Option<TextInputArea>);

    /// Gives assistive technologies the content of a window. `describe` is only called when
    /// somebody listens.
    fn publish(&mut self, id: WindowId, describe: &mut dyn FnMut() -> TreeUpdate);

    /// The pictures that scenes may name; `None` before the first window.
    fn pictures(&mut self) -> Option<&mut Pictures>;

    /// Whether the system draws the buttons of the window, where it has some of its own.
    fn show_system_buttons(&mut self, id: WindowId, shown: bool);

    fn paint(&mut self, id: WindowId, scene: &Scene, fonts: &Fonts) -> Painted;

    /// Ends the loop, once the current turn is over.
    fn quit(&mut self);
}

/// What became of a scene.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Painted {
    Shown,
    /// The window has nothing to draw on for now: hidden, or being resized.
    Later,
    /// The graphics device was replaced. Every picture is gone.
    Reset,
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum HostError {
    #[error("a window could not be opened: {0}")]
    Window(String),
    #[error("no graphics device can be used: {0}")]
    Graphics(String),
}

/// What happens to a window from outside.
#[derive(Clone, Debug, PartialEq)]
pub enum WindowInput {
    Input(Input),
    Resized {
        size: Size,
        scale: f32,
    },
    /// Where the window rests, to put it back there next time.
    Placed(WindowPlacement),
    CloseRequested,
    /// Nobody can see the window; nothing has to be drawn until it is uncovered.
    Covered(bool),
    /// How many pictures per second its screen shows.
    Refresh {
        hertz: f64,
    },
    Accessibility(AccessibilityRequest),
}

/// The services of the operating system.
pub struct System {
    pub clipboard: Box<dyn Clipboard>,
    pub dialogs: Box<dyn FileDialogs>,
    pub fetcher: Box<dyn Fetcher>,
    pub desktop: Box<dyn Desktop>,
    pub notifier: Box<dyn Notifier>,
    pub printer: Box<dyn Printer>,
    /// Only macOS has one.
    pub menu_bar: Option<Box<dyn MenuBar>>,
    /// What they answer.
    pub events: Receiver<SystemEvent>,
}

impl std::fmt::Debug for System {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("System").finish_non_exhaustive()
    }
}

pub trait Printer {
    /// Hands a PDF to the print dialog, then deletes it.
    fn print(&mut self, file: PathBuf);
}

/// Chromium, and what only this program asks of it.
pub trait Engine: WebEngine {
    /// Judges the requests of every page from now on.
    fn set_filter(&mut self, filter: Arc<dyn RequestFilter>);

    /// Whether pages say what they show to assistive technologies. Only while someone listens: it
    /// slows them down.
    fn describe_pages(&mut self, wanted: bool);

    /// Whether [`Self::page_description`] has something to say.
    fn has_news(&self, tab: TabId) -> bool;

    /// The content of a page, or what changed in it since the last time.
    fn page_description(&mut self, tab: TabId, telling: Telling) -> Option<PageDescription>;

    fn is_in_page(&self, tab: TabId, node: NodeId) -> bool;

    /// Does to a node of a page what an assistive technology asks.
    fn act_on_page(&mut self, tab: TabId, request: &ActionRequest);

    /// The most pictures per second a page has to paint.
    fn set_frame_rate(&mut self, per_second: u32);
}

impl Engine for CefEngine {
    fn set_filter(&mut self, filter: Arc<dyn RequestFilter>) {
        self.set_request_filter(Some(filter));
    }

    fn describe_pages(&mut self, wanted: bool) {
        Self::describe_pages(self, wanted);
    }

    fn has_news(&self, tab: TabId) -> bool {
        Self::has_news(self, tab)
    }

    fn page_description(&mut self, tab: TabId, telling: Telling) -> Option<PageDescription> {
        Self::page_description(self, tab, telling)
    }

    fn is_in_page(&self, tab: TabId, node: NodeId) -> bool {
        Self::is_in_page(self, tab, node)
    }

    fn act_on_page(&mut self, tab: TabId, request: &ActionRequest) {
        Self::act_on_page(self, tab, request);
    }

    fn set_frame_rate(&mut self, per_second: u32) {
        self.paint_at(per_second);
    }
}
