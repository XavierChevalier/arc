//! The three round buttons of a window, placed inside our own sidebar.

use objc2::Message;
use objc2::rc::Retained;
use objc2_app_kit::{NSButton, NSView, NSWindow, NSWindowButton, NSWindowStyleMask};
use objc2_foundation::NSPoint;
use solstice_ui::geometry::Point;
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::Window;

const BUTTONS: [NSWindowButton; 3] = [
    NSWindowButton::CloseButton,
    NSWindowButton::MiniaturizeButton,
    NSWindowButton::ZoomButton,
];

/// To call as soon as winit made a window.
pub(crate) fn complete(window: &Window) {
    if let Some(view) = view_of(window) {
        super::view::teach(&view);
    }
}

/// Where the pointer is now, from the top left corner of the window.
pub(crate) fn pointer(window: &Window) -> Option<Point> {
    let view = view_of(window)?;
    let place = view.window()?.mouseLocationOutsideOfEventStream();
    let place = view.convertPoint_fromView(place, None);
    Some(Point::new(place.x as f32, place.y as f32))
}

/// Puts the top left corner of the first button at `offset` from that of the window. The system
/// moves the buttons back whenever it lays out the title bar: when the size, the title, the theme
/// or the focus change, and after full screen. What is already in place is left alone.
pub(crate) fn place_traffic_lights(window: &Window, offset: Point) {
    let Some(window) = native(window) else {
        return;
    };
    // In full screen the title bar lives in a window of the system, and slides in with the menus.
    if window.styleMask().contains(NSWindowStyleMask::FullScreen) {
        return;
    }
    let buttons = buttons_of(&window);
    let [first, second, ..] = buttons.as_slice() else {
        return;
    };
    // The buttons sit in the title bar, which fills a container at the top of the window. The
    // container grows so that the buttons have room below its original height.
    // SAFETY: the views belong to the window, and are used on the main thread only.
    let Some(container) = (unsafe { first.superview().and_then(|bar| bar.superview()) }) else {
        return;
    };
    let spacing = second.frame().origin.x - first.frame().origin.x;
    let (x, y) = (f64::from(offset.x), f64::from(offset.y));
    let button_height = first.frame().size.height;
    let mut frame = container.frame();
    // Vertical coordinates grow upwards.
    frame.size.height = button_height + 2.0 * y;
    frame.origin.y = window.frame().size.height - frame.size.height;
    if container.frame() != frame {
        container.setFrame(frame);
    }
    for (rank, button) in (0_u32..).zip(&buttons) {
        let origin = NSPoint::new(x + f64::from(rank) * spacing, y);
        if button.frame().origin != origin {
            button.setFrameOrigin(origin);
        }
    }
}

pub(crate) fn show_traffic_lights(window: &Window, shown: bool) {
    let window = native(window);
    for button in window.iter().flat_map(|window| buttons_of(window)) {
        button.setHidden(!shown);
    }
}

fn buttons_of(window: &NSWindow) -> Vec<Retained<NSButton>> {
    let buttons = BUTTONS.into_iter();
    buttons
        .filter_map(|button| window.standardWindowButton(button))
        .collect()
}

fn native(window: &Window) -> Option<Retained<NSWindow>> {
    view_of(window)?.window()
}

fn view_of(window: &Window) -> Option<Retained<NSView>> {
    // Only given on the main thread.
    let RawWindowHandle::AppKit(handle) = window.window_handle().ok()?.as_raw() else {
        return None;
    };
    // SAFETY: winit gives a valid view, alive as long as its window, which we borrow.
    let view: &NSView = unsafe { handle.ns_view.cast().as_ref() };
    Some(view.retain())
}
