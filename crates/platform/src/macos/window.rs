//! The three round buttons of a window, placed inside our own sidebar.

use objc2::rc::Retained;
use objc2_app_kit::{NSView, NSWindow, NSWindowButton};
use objc2_foundation::NSPoint;
use solstice_ui::geometry::Point;
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::Window;

const BUTTONS: [NSWindowButton; 3] = [
    NSWindowButton::CloseButton,
    NSWindowButton::MiniaturizeButton,
    NSWindowButton::ZoomButton,
];

/// Puts the top left corner of the first button at `offset` from that of the window. The system
/// moves the buttons back whenever it lays out the title bar, hence after each change of size.
pub(crate) fn place_traffic_lights(window: &Window, offset: Point) {
    let Some(window) = native(window) else {
        return;
    };
    let buttons: Vec<_> = BUTTONS
        .into_iter()
        .filter_map(|button| window.standardWindowButton(button))
        .collect();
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
    container.setFrame(frame);
    for (rank, button) in (0_u32..).zip(&buttons) {
        button.setFrameOrigin(NSPoint::new(x + f64::from(rank) * spacing, y));
    }
}

fn native(window: &Window) -> Option<Retained<NSWindow>> {
    // Only given on the main thread.
    let RawWindowHandle::AppKit(handle) = window.window_handle().ok()?.as_raw() else {
        return None;
    };
    // SAFETY: winit gives a valid view, alive as long as its window, which we borrow.
    let view: &NSView = unsafe { handle.ns_view.cast().as_ref() };
    view.window()
}
