//! Keys that edit a text on macOS: `Cmd+Left`, `Ctrl+K` and their like.
//!
//! `AppKit` turns them into commands for the view that has the keyboard, and Chromium's own view
//! sends these along with the key. A page drawn off screen has no such view: the commands are
//! ours to give. The page still sees the key first, and may keep it for itself.

use super::appkit;
use serde_json::{Value, json};
use solstice_application::ports::engine::{KeyInput, Modifiers};
use solstice_domain::shortcuts::Platform;

/// Letters of an American keyboard by their code on macOS, from 0; a space where there is none.
const PLACES: &str = "ASDFHGZXCV BQWERYT             OU IP LJ K    NM";

/// The parameters of `Input.dispatchKeyEvent` for a press that commands a text; `None` for any
/// other key, which goes the usual way.
pub(crate) fn command(input: &KeyInput, platform: Platform) -> Option<Value> {
    if platform != Platform::MacOs || !input.pressed {
        return None;
    }
    let command = meaning(input.virtual_key, input.modifiers)?;
    let Modifiers {
        shift,
        control,
        alt,
        meta,
    } = input.modifiers;
    let held = [(alt, 1), (control, 2), (meta, 4), (shift, 8)];
    let held: u8 = held
        .iter()
        .filter_map(|(held, flag)| held.then_some(flag))
        .sum();
    let (key, code) = names(input);
    Some(json!({
        "type": "rawKeyDown",
        "modifiers": held,
        "windowsVirtualKeyCode": input.virtual_key,
        "key": key,
        "code": code,
        "autoRepeat": input.repeat,
        "isSystemKey": appkit::belongs_to_the_system(input),
        "commands": [command],
    }))
}

/// The usual bindings of the system, less those that Chromium applies by itself.
fn meaning(virtual_key: u16, held: Modifiers) -> Option<String> {
    const COMMAND: Modifiers = Modifiers {
        shift: false,
        control: false,
        alt: false,
        meta: true,
    };
    const CONTROL: Modifiers = Modifiers {
        control: true,
        meta: false,
        ..COMMAND
    };
    const OPTION: Modifiers = Modifiers {
        alt: true,
        meta: false,
        ..COMMAND
    };
    let base = Modifiers {
        shift: false,
        ..held
    };
    let moves = match (base, virtual_key) {
        (COMMAND, 0x25) => Some("MoveToLeftEndOfLine"),
        (COMMAND, 0x27) => Some("MoveToRightEndOfLine"),
        (COMMAND, 0x26) => Some("MoveToBeginningOfDocument"),
        (COMMAND, 0x28) => Some("MoveToEndOfDocument"),
        (OPTION, 0x26) if held.shift => Some("MoveParagraphBackward"),
        (OPTION, 0x28) if held.shift => Some("MoveParagraphForward"),
        (CONTROL, _) => match char::from_u32(virtual_key.into())? {
            'A' => Some("MoveToBeginningOfParagraph"),
            'E' => Some("MoveToEndOfParagraph"),
            'B' => Some("MoveBackward"),
            'F' => Some("MoveForward"),
            'N' => Some("MoveDown"),
            'P' => Some("MoveUp"),
            _ => None,
        },
        _ => None,
    };
    if let Some(name) = moves {
        let extends = if held.shift { "AndModifySelection" } else { "" };
        return Some(format!("{name}{extends}"));
    }
    let changes = match (held, virtual_key) {
        (COMMAND, 0x08) => "DeleteToBeginningOfLine",
        (CONTROL, _) => match char::from_u32(virtual_key.into())? {
            'D' => "DeleteForward",
            'H' => "DeleteBackward",
            'K' => "DeleteToEndOfParagraph",
            'T' => "Transpose",
            'Y' => "Yank",
            _ => return None,
        },
        _ => return None,
    };
    Some(changes.to_owned())
}

/// What scripts call the key: by its meaning, then by its place on the keyboard.
fn names(input: &KeyInput) -> (String, String) {
    let named = match input.virtual_key {
        0x08 => "Backspace",
        0x25 => "ArrowLeft",
        0x26 => "ArrowUp",
        0x27 => "ArrowRight",
        0x28 => "ArrowDown",
        _ => {
            let letter = char::from_u32(input.virtual_key.into()).unwrap_or_default();
            let letter = if input.modifiers.shift {
                letter
            } else {
                letter.to_ascii_lowercase()
            };
            let place = usize::try_from(input.native_key).ok();
            let place = place.and_then(|place| PLACES.chars().nth(place));
            let place = place.filter(|place| *place != ' ');
            let code = place.map(|place| format!("Key{place}"));
            return (letter.to_string(), code.unwrap_or_default());
        }
    };
    (named.to_owned(), named.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    const LEFT: u16 = 0x25;

    fn pressed(virtual_key: u16, native_key: u32, held: &str) -> KeyInput {
        KeyInput {
            pressed: true,
            repeat: false,
            virtual_key,
            native_key,
            text: None,
            written: None,
            modifiers: Modifiers {
                shift: held.contains("Shift"),
                control: held.contains("Ctrl"),
                alt: held.contains("Alt"),
                meta: held.contains("Cmd"),
            },
        }
    }

    fn on_a_mac(virtual_key: u16, held: &str) -> Option<String> {
        let command = command(&pressed(virtual_key, 0, held), Platform::MacOs)?;
        Some(command["commands"][0].as_str().unwrap().to_owned())
    }

    #[test]
    fn command_and_control_move_in_a_text() {
        assert_eq!(on_a_mac(LEFT, "Cmd").unwrap(), "MoveToLeftEndOfLine");
        let letter = |letter: char| on_a_mac(letter as u16, "Ctrl");
        assert_eq!(letter('E').unwrap(), "MoveToEndOfParagraph");
        assert_eq!(letter('K').unwrap(), "DeleteToEndOfParagraph");
        assert_eq!(letter('C'), None);
    }

    #[test]
    fn shift_selects_what_is_crossed_but_does_not_delete() {
        let extended = "MoveToLeftEndOfLineAndModifySelection";
        assert_eq!(on_a_mac(LEFT, "Cmd+Shift").unwrap(), extended);
        assert_eq!(on_a_mac('K' as u16, "Ctrl+Shift"), None);
    }

    #[test]
    fn keys_that_chromium_or_the_browser_know_are_left_to_them() {
        for held in ["", "Shift", "Alt", "Cmd+Alt", "Cmd+Ctrl"] {
            assert_eq!(on_a_mac(LEFT, held), None, "{held}");
        }
        assert_eq!(on_a_mac('A' as u16, "Cmd"), None);
    }

    #[test]
    fn only_a_press_on_a_mac_is_a_command() {
        let left = pressed(LEFT, 0x7B, "Cmd");
        assert_eq!(command(&left, Platform::Linux), None);
        let released = KeyInput {
            pressed: false,
            ..left
        };
        assert_eq!(command(&released, Platform::MacOs), None);
    }

    #[test]
    fn scripts_see_the_letter_and_its_place() {
        // The letter A of a French keyboard is where an American one has Q.
        let event = command(&pressed('A' as u16, 0x0C, "Ctrl"), Platform::MacOs).unwrap();
        assert_eq!(
            (&event["key"], &event["code"]),
            (&json!("a"), &json!("KeyQ"))
        );
        assert_eq!(event["modifiers"], 2);
        for (place, code) in [
            (0x00, "KeyA"),
            (0x20, "KeyU"),
            (0x23, "KeyP"),
            (0x2E, "KeyM"),
        ] {
            let event = command(&pressed('A' as u16, place, "Ctrl"), Platform::MacOs).unwrap();
            assert_eq!(event["code"], code);
        }
    }
}
