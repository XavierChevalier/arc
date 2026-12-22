//! Windows that draw their own frame.
//!
//! On Linux everything is ours: borders, buttons, title bar. On macOS the system keeps its three
//! round buttons, placed inside our sidebar.

mod edges;
mod placement;

pub use edges::WindowEdge;
pub use placement::PlacementTracker;

use crate::input::icon;
use image::ImageFormat;
use placement::{centered, fit, frame_of};
use solstice_application::ports::system::{SystemError, WindowPlacement};
use solstice_domain::geometry::{Rect as Frame, Size};
use solstice_ui::geometry::Point;
use solstice_ui::input::Cursor;
use solstice_ui::scene::Rect;
use winit::dpi::{LogicalPosition, LogicalSize};
use winit::error::ExternalError;
use winit::event_loop::ActiveEventLoop;
use winit::window::{Fullscreen, Icon, Theme, Window, WindowAttributes};

/// How a window starts its life.
#[derive(Clone, Copy, Debug)]
pub struct WindowOptions<'a> {
    pub title: &'a str,
    /// Where the window was last time.
    pub placement: Option<WindowPlacement>,
    /// Without a placement.
    pub size: Size,
    pub min_size: Size,
    /// A square PNG. Ignored by macOS and Wayland, which take it from the installed application.
    pub icon: Option<&'a [u8]>,
    /// Follows the system when absent.
    pub dark: Option<bool>,
    /// What lets it open in front of the other applications, for those systems that ask for it.
    pub invitation: Option<&'a str>,
}

/// Creates a hidden window: the caller prepares accessibility and a first picture, then shows it
/// with `set_visible`.
pub fn create_window(
    event_loop: &ActiveEventLoop,
    options: &WindowOptions<'_>,
) -> Result<Window, SystemError> {
    let main = event_loop.primary_monitor();
    let others = event_loop.available_monitors();
    let monitors: Vec<_> = main
        .into_iter()
        .chain(others)
        .map(|m| frame_of(&m))
        .collect();
    let placement = first_placement(options, &monitors);
    let WindowPlacement {
        frame,
        maximized,
        fullscreen,
    } = placement;
    let mut attributes = Window::default_attributes()
        .with_title(options.title)
        .with_visible(false)
        .with_inner_size(LogicalSize::new(frame.width, frame.height))
        .with_min_inner_size(LogicalSize::new(
            options.min_size.width,
            options.min_size.height,
        ))
        .with_maximized(maximized)
        .with_fullscreen(fullscreen.then_some(Fullscreen::Borderless(None)))
        .with_theme(options.dark.map(theme))
        .with_window_icon(options.icon.and_then(decode_icon));
    #[cfg(target_os = "linux")]
    if let Some(token) = options.invitation {
        use winit::platform::startup_notify::WindowAttributesExtStartupNotify as _;
        let token = winit::window::ActivationToken::from_raw(token.to_owned());
        attributes = attributes.with_activation_token(token);
    }
    if !monitors.is_empty() {
        attributes = attributes.with_position(LogicalPosition::new(frame.x, frame.y));
    }
    let window = event_loop
        .create_window(for_this_system(attributes))
        .map_err(|error| SystemError::Failed(error.to_string()))?;
    #[cfg(target_os = "macos")]
    crate::macos::complete(&window);
    Ok(window)
}

fn first_placement(options: &WindowOptions<'_>, monitors: &[Frame]) -> WindowPlacement {
    match (options.placement, monitors.first()) {
        (Some(placement), _) => WindowPlacement {
            frame: fit(placement.frame, options.min_size, monitors),
            ..placement
        },
        (None, main) => WindowPlacement {
            frame: main.map_or(
                Frame::new(0.0, 0.0, options.size.width, options.size.height),
                |main| centered(options.size, main),
            ),
            maximized: false,
            fullscreen: false,
        },
    }
}

#[cfg(target_os = "macos")]
fn for_this_system(attributes: WindowAttributes) -> WindowAttributes {
    use winit::platform::macos::WindowAttributesExtMacOS;
    attributes
        .with_titlebar_transparent(true)
        .with_title_hidden(true)
        .with_fullsize_content_view(true)
        .with_accepts_first_mouse(true)
}

#[cfg(target_os = "linux")]
fn for_this_system(attributes: WindowAttributes) -> WindowAttributes {
    use winit::platform::wayland::WindowAttributesExtWayland;
    attributes
        .with_decorations(false)
        // For the rounded corners.
        .with_transparent(true)
        // Matches the name of the desktop entry, which gives the window its icon.
        .with_name(crate::APPLICATION_NAME, "")
}

const fn theme(dark: bool) -> Theme {
    if dark { Theme::Dark } else { Theme::Light }
}

fn decode_icon(png: &[u8]) -> Option<Icon> {
    let icon = image::load_from_memory_with_format(png, ImageFormat::Png)
        .map_err(|error| tracing::warn!(%error, "the icon of the window is unusable"))
        .ok()?
        .into_rgba8();
    let (width, height) = icon.dimensions();
    Icon::from_rgba(icon.into_raw(), width, height).ok()
}

/// What the interface asks of the window it is drawn in.
pub trait WindowControls {
    /// Follows the pointer until the button is released. Call it while the button is down.
    fn start_moving(&self);
    fn start_resizing(&self, edge: WindowEdge);
    /// Also what a double click on the title bar does.
    fn toggle_maximized(&self);
    fn toggle_fullscreen(&self);
    /// The menu of the window manager, on a right click on the title bar.
    fn show_system_menu(&self, position: Point);
    fn show_cursor(&self, cursor: Cursor);
    /// Where the pointer is in the window, when the system can be asked: macOS says nothing of its
    /// movements while something is dragged from another application.
    fn pointer(&self) -> Option<Point>;
    /// Where text is being typed, for the window of the input method; `None` when nowhere.
    fn set_text_area(&self, area: Option<Rect>);
    /// Puts the three buttons of macOS at this distance from the top left corner. To call again
    /// when the window changes size and with each frame. Does nothing elsewhere.
    fn place_traffic_lights(&self, offset: Point);
    /// Hides the three buttons of macOS, or brings them back. Does nothing elsewhere.
    fn show_traffic_lights(&self, shown: bool);
}

impl WindowControls for Window {
    fn start_moving(&self) {
        log(self.drag_window());
    }

    fn start_resizing(&self, edge: WindowEdge) {
        log(self.drag_resize_window(edge.direction()));
    }

    fn toggle_maximized(&self) {
        self.set_maximized(!self.is_maximized());
    }

    fn toggle_fullscreen(&self) {
        let next = match self.fullscreen() {
            Some(_) => None,
            None => Some(Fullscreen::Borderless(None)),
        };
        self.set_fullscreen(next);
    }

    fn show_system_menu(&self, position: Point) {
        self.show_window_menu(LogicalPosition::new(position.x, position.y));
    }

    fn show_cursor(&self, cursor: Cursor) {
        let icon = icon(cursor);
        self.set_cursor_visible(icon.is_some());
        if let Some(icon) = icon {
            self.set_cursor(icon);
        }
    }

    fn pointer(&self) -> Option<Point> {
        #[cfg(target_os = "macos")]
        let place = crate::macos::pointer(self);
        #[cfg(not(target_os = "macos"))]
        let place = None;
        place
    }

    fn set_text_area(&self, area: Option<Rect>) {
        self.set_ime_allowed(area.is_some());
        if let Some(area) = area {
            self.set_ime_cursor_area(
                LogicalPosition::new(area.x, area.y),
                LogicalSize::new(area.width, area.height),
            );
        }
    }

    fn place_traffic_lights(&self, offset: Point) {
        #[cfg(target_os = "macos")]
        crate::macos::place_traffic_lights(self, offset);
        #[cfg(not(target_os = "macos"))]
        let _ = offset;
    }

    fn show_traffic_lights(&self, shown: bool) {
        #[cfg(target_os = "macos")]
        crate::macos::show_traffic_lights(self, shown);
        #[cfg(not(target_os = "macos"))]
        let _ = shown;
    }
}

/// Moving a window can fail when the button was released in the meantime.
fn log(result: Result<(), ExternalError>) {
    if let Err(error) = result {
        tracing::debug!(%error, "the window manager refused");
    }
}
