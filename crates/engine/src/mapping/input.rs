use cef::sys::cef_event_flags_t as Flag;
use cef::{MouseButtonType, MouseEvent};
use solstice_application::ports::engine::{Button, Buttons, Modifiers};
use solstice_domain::geometry::Point;

/// Bits describing what is held down during an event.
pub(crate) fn flags(modifiers: Modifiers, buttons: Buttons) -> u32 {
    [
        (modifiers.shift, Flag::EVENTFLAG_SHIFT_DOWN),
        (modifiers.control, Flag::EVENTFLAG_CONTROL_DOWN),
        (modifiers.alt, Flag::EVENTFLAG_ALT_DOWN),
        (modifiers.meta, Flag::EVENTFLAG_COMMAND_DOWN),
        (buttons.left, Flag::EVENTFLAG_LEFT_MOUSE_BUTTON),
        (buttons.middle, Flag::EVENTFLAG_MIDDLE_MOUSE_BUTTON),
        (buttons.right, Flag::EVENTFLAG_RIGHT_MOUSE_BUTTON),
    ]
    .into_iter()
    .filter(|(held, _)| *held)
    .fold(0, |all, (_, flag)| all | flag.0)
}

pub(crate) fn precise_wheel() -> u32 {
    Flag::EVENTFLAG_PRECISION_SCROLLING_DELTA.0
}

pub(crate) fn mouse(position: Point, flags: u32) -> MouseEvent {
    // Rounding down keeps a pointer inside the page inside of it, even at its last pixel.
    MouseEvent {
        x: position.x.floor() as i32,
        y: position.y.floor() as i32,
        modifiers: flags,
    }
}

/// What a button of the pointer does in a page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Press {
    Click(MouseButtonType),
    Back,
    Forward,
}

pub(crate) fn press(button: Button) -> Press {
    match button {
        Button::Left => Press::Click(MouseButtonType::LEFT),
        Button::Middle => Press::Click(MouseButtonType::MIDDLE),
        Button::Right => Press::Click(MouseButtonType::RIGHT),
        Button::Back => Press::Back,
        Button::Forward => Press::Forward,
    }
}

pub(crate) fn set_held(buttons: &mut Buttons, button: Button, held: bool) {
    match button {
        Button::Left => buttons.left = held,
        Button::Middle => buttons.middle = held,
        Button::Right => buttons.right = held,
        Button::Back | Button::Forward => {}
    }
}

/// Splits a movement into whole pixels, which Chromium understands, and a remainder to add to the
/// next one: slow two-finger scrolling would otherwise be lost.
pub(crate) fn whole_pixels(movement: f32) -> (i32, f32) {
    if movement.is_finite() {
        let whole = movement.clamp(-32_000.0, 32_000.0).trunc();
        (whole as i32, (movement - whole).clamp(-1.0, 1.0))
    } else {
        (0, 0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn nothing_held_sets_no_flag() {
        assert_eq!(flags(Modifiers::default(), Buttons::default()), 0);
    }

    #[test]
    fn a_position_is_rounded_towards_the_page() {
        let event = mouse(Point::new(99.9, -0.5), 0);
        assert_eq!((event.x, event.y), (99, -1));
    }

    #[test]
    fn small_movements_add_up() {
        let mut rest = 0.0;
        let mut total = 0;
        for _ in 0..10 {
            let (whole, left) = whole_pixels(0.25 + rest);
            total += whole;
            rest = left;
        }
        assert_eq!(total, 2);
    }

    proptest! {
        #[test]
        fn every_combination_has_its_own_flags(a in any::<[bool; 7]>(), b in any::<[bool; 7]>()) {
            let combine = |held: [bool; 7]| {
                flags(
                    Modifiers { shift: held[0], control: held[1], alt: held[2], meta: held[3] },
                    Buttons { left: held[4], middle: held[5], right: held[6] },
                )
            };
            prop_assert_eq!(a == b, combine(a) == combine(b));
        }

        #[test]
        fn splitting_a_movement_loses_nothing(movement in -30_000.0_f32..30_000.0) {
            let (whole, rest) = whole_pixels(movement);
            prop_assert!((whole as f32 + rest - movement).abs() < 0.01);
            prop_assert!(rest.abs() < 1.0);
        }
    }
}
