//! Buttons, wheels and pointer shapes.

use solstice_application::ports::engine;
use solstice_ui::input::{Cursor, PointerButton, WheelDelta};
use winit::event::{MouseButton, MouseScrollDelta};
use winit::window::CursorIcon;

/// `None` for the extra buttons of some mice, which mean nothing to a browser.
pub(super) const fn button(button: MouseButton) -> Option<PointerButton> {
    Some(match button {
        MouseButton::Left => PointerButton::Primary,
        MouseButton::Middle => PointerButton::Middle,
        MouseButton::Right => PointerButton::Secondary,
        MouseButton::Back => PointerButton::Back,
        MouseButton::Forward => PointerButton::Forward,
        MouseButton::Other(_) => return None,
    })
}

pub(super) fn wheel(delta: MouseScrollDelta, scale: f64, shift: bool) -> WheelDelta {
    match delta {
        // macOS turns the wheel sideways by itself when Shift is held; Linux does not.
        MouseScrollDelta::LineDelta(0.0, y) if shift => WheelDelta::Lines { x: y, y: 0.0 },
        MouseScrollDelta::LineDelta(x, y) => WheelDelta::Lines { x, y },
        MouseScrollDelta::PixelDelta(position) => {
            let position = position.to_logical(scale);
            WheelDelta::Pixels {
                x: position.x,
                y: position.y,
            }
        }
    }
}

pub const fn page_button(button: PointerButton) -> engine::Button {
    match button {
        PointerButton::Primary => engine::Button::Left,
        PointerButton::Middle => engine::Button::Middle,
        PointerButton::Secondary => engine::Button::Right,
        PointerButton::Back => engine::Button::Back,
        PointerButton::Forward => engine::Button::Forward,
    }
}

/// The shape a page asked for, in the words of the toolkit.
pub const fn page_cursor(cursor: engine::Cursor) -> Cursor {
    match cursor {
        engine::Cursor::Default => Cursor::Default,
        engine::Cursor::Pointer => Cursor::Pointer,
        engine::Cursor::Text => Cursor::Text,
        engine::Cursor::Move => Cursor::Move,
        engine::Cursor::Grab => Cursor::Grab,
        engine::Cursor::Grabbing => Cursor::Grabbing,
        engine::Cursor::NotAllowed => Cursor::NotAllowed,
        engine::Cursor::Crosshair => Cursor::Crosshair,
        engine::Cursor::Wait => Cursor::Wait,
        engine::Cursor::Progress => Cursor::Progress,
        engine::Cursor::Help => Cursor::Help,
        engine::Cursor::ResizeHorizontal => Cursor::ResizeHorizontal,
        engine::Cursor::ResizeVertical => Cursor::ResizeVertical,
        engine::Cursor::ResizeDiagonalDown => Cursor::ResizeDiagonalDown,
        engine::Cursor::ResizeDiagonalUp => Cursor::ResizeDiagonalUp,
        engine::Cursor::ZoomIn => Cursor::ZoomIn,
        engine::Cursor::ZoomOut => Cursor::ZoomOut,
        engine::Cursor::Hidden => Cursor::Hidden,
    }
}

/// `None` when the pointer must be hidden.
pub(crate) const fn icon(cursor: Cursor) -> Option<CursorIcon> {
    Some(match cursor {
        Cursor::Default => CursorIcon::Default,
        Cursor::Pointer => CursorIcon::Pointer,
        Cursor::Text => CursorIcon::Text,
        Cursor::Move => CursorIcon::Move,
        Cursor::Grab => CursorIcon::Grab,
        Cursor::Grabbing => CursorIcon::Grabbing,
        Cursor::NotAllowed => CursorIcon::NotAllowed,
        Cursor::Crosshair => CursorIcon::Crosshair,
        Cursor::Wait => CursorIcon::Wait,
        Cursor::Progress => CursorIcon::Progress,
        Cursor::Help => CursorIcon::Help,
        Cursor::ResizeHorizontal => CursorIcon::EwResize,
        Cursor::ResizeVertical => CursorIcon::NsResize,
        Cursor::ResizeDiagonalDown => CursorIcon::NwseResize,
        Cursor::ResizeDiagonalUp => CursorIcon::NeswResize,
        Cursor::ZoomIn => CursorIcon::ZoomIn,
        Cursor::ZoomOut => CursorIcon::ZoomOut,
        Cursor::Hidden => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use winit::dpi::PhysicalPosition;

    #[test]
    fn touchpad_movements_are_counted_in_logical_pixels() {
        let delta = MouseScrollDelta::PixelDelta(PhysicalPosition::new(4.0, -10.0));
        let expected = WheelDelta::Pixels { x: 2.0, y: -5.0 };
        assert_eq!(wheel(delta, 2.0, true), expected);
    }

    #[test]
    fn shift_turns_the_wheel_sideways() {
        let delta = MouseScrollDelta::LineDelta(0.0, 1.0);
        assert_eq!(
            wheel(delta, 1.0, true),
            WheelDelta::Lines { x: 1.0, y: 0.0 }
        );
        assert_eq!(
            wheel(delta, 1.0, false),
            WheelDelta::Lines { x: 0.0, y: 1.0 }
        );
    }

    #[test]
    fn unknown_buttons_are_ignored() {
        assert_eq!(button(MouseButton::Back), Some(PointerButton::Back));
        assert_eq!(button(MouseButton::Other(9)), None);
    }
}
