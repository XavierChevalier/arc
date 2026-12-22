//! From the events of winit to the input of the toolkit, and on to pages.

mod clicks;
mod key_codes;
mod keys;
mod pointer;

pub use clicks::ClickCounter;
#[cfg(any(target_os = "macos", test))]
pub(crate) use key_codes::us_character;
pub use keys::{page_key, page_modifiers, shortcut_press};
pub(crate) use pointer::icon;
pub use pointer::{page_button, page_cursor, swipes_turn_pages};

use solstice_ui::geometry::Point;
use solstice_ui::input::{Input, Modifiers, Platform};
use std::path::PathBuf;
use winit::event::{ElementState, Ime, MouseButton, WindowEvent};

/// Remembers what winit tells only once: the scale of the window and the modifiers held.
#[derive(Clone, Debug)]
pub struct InputTranslator {
    scale: f64,
    modifiers: Modifiers,
    dropped: Vec<PathBuf>,
}

impl InputTranslator {
    /// `scale` is the number of physical pixels per logical one.
    pub fn new(scale: f64) -> Self {
        Self {
            scale,
            modifiers: Modifiers::NONE,
            dropped: Vec::new(),
        }
    }

    /// `None` for events that are not input, and for those that need [`Self::finish`].
    pub fn translate(&mut self, event: &WindowEvent) -> Option<Input> {
        match event {
            WindowEvent::CursorMoved { position, .. } => {
                let position = position.to_logical(self.scale);
                Some(Input::PointerMoved(Point::new(position.x, position.y)))
            }
            WindowEvent::CursorLeft { .. } => Some(Input::PointerLeft),
            WindowEvent::MouseInput { state, button, .. } => mouse_button(*state, *button),
            WindowEvent::MouseWheel { delta, phase, .. } => {
                if let Some(resting) = pointer::fingers(*delta, *phase, Platform::CURRENT) {
                    return Some(Input::FingersResting(resting));
                }
                let delta = pointer::wheel(*delta, self.scale, self.modifiers.shift);
                Some(Input::Wheel(delta))
            }
            // The end of the gesture brings nothing.
            WindowEvent::PinchGesture { delta, .. } if *delta != 0.0 => {
                Some(Input::Pinch(*delta as f32))
            }
            WindowEvent::ModifiersChanged(modifiers) => {
                self.modifiers = keys::modifiers(modifiers.state());
                Some(Input::ModifiersChanged(self.modifiers))
            }
            // Synthetic presses only tell which keys are down when the window gets the focus.
            WindowEvent::KeyboardInput {
                is_synthetic: true,
                event,
                ..
            } if event.state.is_pressed() => None,
            WindowEvent::KeyboardInput { event, .. } => {
                let input = keys::key_input(event, self.modifiers);
                Some(match event.state {
                    ElementState::Pressed => Input::KeyDown(input),
                    ElementState::Released => Input::KeyUp(input),
                })
            }
            WindowEvent::Ime(Ime::Preedit(text, cursor)) => Some(Input::ImePreedit {
                text: text.clone(),
                cursor: *cursor,
            }),
            WindowEvent::Ime(Ime::Commit(text)) => Some(Input::ImeCommit(text.clone())),
            WindowEvent::Focused(focused) => Some(Input::WindowFocused(*focused)),
            WindowEvent::DroppedFile(path) => {
                self.dropped.push(path.clone());
                None
            }
            WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
                self.scale = *scale_factor;
                None
            }
            _ => None,
        }
    }

    /// Call it when no event is left for now. winit reports dropped files one by one; this puts
    /// those of the same gesture back together.
    pub fn finish(&mut self) -> Option<Input> {
        let paths = std::mem::take(&mut self.dropped);
        (!paths.is_empty()).then_some(Input::FilesDropped(paths))
    }
}

fn mouse_button(state: ElementState, button: MouseButton) -> Option<Input> {
    let button = pointer::button(button)?;
    Some(match state {
        ElementState::Pressed => Input::PointerPressed(button),
        ElementState::Released => Input::PointerReleased(button),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use solstice_ui::input::{PointerButton, WheelDelta};
    use winit::dpi::PhysicalPosition;
    use winit::event::{DeviceId, MouseScrollDelta, TouchPhase};
    use winit::keyboard::ModifiersState;

    #[test]
    fn fingers_that_leave_the_touchpad_are_told_apart_from_a_movement() {
        let mut translator = InputTranslator::new(1.0);
        let mut slide = |x, phase| {
            translator.translate(&WindowEvent::MouseWheel {
                device_id: DeviceId::dummy(),
                delta: MouseScrollDelta::PixelDelta(PhysicalPosition::new(x, 0.0)),
                phase,
            })
        };
        let moved = |x| Some(Input::Wheel(WheelDelta::Pixels { x, y: 0.0 }));
        assert_eq!(slide(4.0, TouchPhase::Moved), moved(4.0));
        assert_eq!(slide(2.0, TouchPhase::Ended), moved(2.0));
        assert_eq!(
            slide(0.0, TouchPhase::Ended),
            Some(Input::FingersResting(false))
        );
    }

    #[test]
    fn positions_are_in_logical_pixels() {
        let mut translator = InputTranslator::new(2.0);
        let moved = WindowEvent::CursorMoved {
            device_id: DeviceId::dummy(),
            position: PhysicalPosition::new(30.0, 50.0),
        };
        assert_eq!(
            translator.translate(&moved),
            Some(Input::PointerMoved(Point::new(15.0, 25.0)))
        );
    }

    #[test]
    fn a_pinch_says_how_much_it_makes_things_grow() {
        let mut translator = InputTranslator::new(2.0);
        let mut pinch = |delta| {
            translator.translate(&WindowEvent::PinchGesture {
                device_id: DeviceId::dummy(),
                delta,
                phase: TouchPhase::Moved,
            })
        };
        assert_eq!(pinch(0.25), Some(Input::Pinch(0.25)));
        assert_eq!(pinch(0.0), None);
    }

    #[test]
    fn modifiers_are_remembered() {
        let mut translator = InputTranslator::new(1.0);
        let changed = WindowEvent::ModifiersChanged(ModifiersState::CONTROL.into());
        assert_eq!(
            translator.translate(&changed),
            Some(Input::ModifiersChanged(Modifiers::CONTROL))
        );
        assert!(translator.modifiers.control);
    }

    #[test]
    fn buttons_go_down_and_up() {
        assert_eq!(
            mouse_button(ElementState::Released, MouseButton::Right),
            Some(Input::PointerReleased(PointerButton::Secondary))
        );
        assert_eq!(
            mouse_button(ElementState::Pressed, MouseButton::Other(12)),
            None
        );
    }

    #[test]
    fn files_dropped_together_stay_together() {
        let mut translator = InputTranslator::new(1.0);
        for name in ["/a", "/b"] {
            let dropped = WindowEvent::DroppedFile(name.into());
            assert_eq!(translator.translate(&dropped), None);
        }
        let expected = Input::FilesDropped(vec!["/a".into(), "/b".into()]);
        assert_eq!(translator.finish(), Some(expected));
        assert_eq!(translator.finish(), None);
    }

    #[test]
    fn composed_text_keeps_its_cursor() {
        let mut translator = InputTranslator::new(1.0);
        let preedit = WindowEvent::Ime(Ime::Preedit("にほ".into(), Some((3, 6))));
        assert_eq!(
            translator.translate(&preedit),
            Some(Input::ImePreedit {
                text: "にほ".into(),
                cursor: Some((3, 6))
            })
        );
        let commit = WindowEvent::Ime(Ime::Commit("日本".into()));
        assert_eq!(
            translator.translate(&commit),
            Some(Input::ImeCommit("日本".into()))
        );
    }
}
