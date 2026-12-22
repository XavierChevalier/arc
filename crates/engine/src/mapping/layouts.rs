//! Keyboards that are not American.
//!
//! On Linux, the events we may give to Chromium say which key was pressed, and it reads what is
//! written on that key from an American keyboard: a page would hear `2` where a French one says
//! `é`, and `8` for a backslash. Terminals and editors in pages type what they hear. The developer
//! tools can say it.

use serde_json::{Value, json};
use solstice_application::ports::engine::{KeyInput, Modifiers};

/// How to press or release the key through the developer tools, when what is written on it is not
/// what Chromium would believe. `typed` is what it types.
pub(crate) fn foreign(input: &KeyInput, typed: &str) -> Option<Value> {
    if !cfg!(target_os = "linux") {
        return None;
    }
    let written = input.written.as_deref()?;
    if american(input.virtual_key, input.modifiers.shift).is_some_and(|key| written == key) {
        return None;
    }
    let code = code(input.native_key)?;
    let kind = match (input.pressed, typed.is_empty()) {
        (false, _) => "keyUp",
        (true, true) => "rawKeyDown",
        (true, false) => "keyDown",
    };
    Some(json!({
        "type": kind,
        "key": written,
        "code": code,
        "text": typed,
        "unmodifiedText": typed,
        "windowsVirtualKeyCode": input.virtual_key,
        "nativeVirtualKeyCode": input.native_key,
        "modifiers": held(input.modifiers),
        "autoRepeat": input.repeat,
        "isKeypad": code.starts_with("Numpad"),
    }))
}

fn held(modifiers: Modifiers) -> u8 {
    let Modifiers {
        shift,
        control,
        alt,
        meta,
    } = modifiers;
    u8::from(alt) | u8::from(control) << 1 | u8::from(meta) << 2 | u8::from(shift) << 3
}

/// What Chromium believes is written on a key, given its Windows code.
fn american(virtual_key: u16, shift: bool) -> Option<&'static str> {
    const LETTERS: [&str; 2] = ["abcdefghijklmnopqrstuvwxyz", "ABCDEFGHIJKLMNOPQRSTUVWXYZ"];
    const DIGITS: [&str; 2] = ["0123456789", ")!@#$%^&*("];
    const SIGNS: [&str; 2] = [";=,-./`", ":+<_>?~"];
    const BRACKETS: [&str; 2] = ["[\\]'", "{|}\""];
    const KEYPAD: &str = "0123456789*+ -./";
    let (row, first) = match virtual_key {
        0x20 => return Some(" "),
        0x30..=0x39 => (DIGITS[usize::from(shift)], 0x30),
        0x41..=0x5a => (LETTERS[usize::from(shift)], 0x41),
        0x60..=0x6f => (KEYPAD, 0x60),
        0xba..=0xc0 => (SIGNS[usize::from(shift)], 0xba),
        0xdb..=0xde => (BRACKETS[usize::from(shift)], 0xdb),
        _ => return None,
    };
    let place = usize::from(virtual_key - first);
    row.get(place..=place)
}

/// The name pages give to a key that types something, from its X11 number.
fn code(native: u32) -> Option<&'static str> {
    #[rustfmt::skip]
    const ROWS: [(u32, &[&str]); 7] = [
        (10, &["Digit1", "Digit2", "Digit3", "Digit4", "Digit5", "Digit6", "Digit7", "Digit8",
            "Digit9", "Digit0", "Minus", "Equal"]),
        (24, &["KeyQ", "KeyW", "KeyE", "KeyR", "KeyT", "KeyY", "KeyU", "KeyI", "KeyO", "KeyP",
            "BracketLeft", "BracketRight"]),
        (38, &["KeyA", "KeyS", "KeyD", "KeyF", "KeyG", "KeyH", "KeyJ", "KeyK", "KeyL",
            "Semicolon", "Quote", "Backquote"]),
        (51, &["Backslash", "KeyZ", "KeyX", "KeyC", "KeyV", "KeyB", "KeyN", "KeyM", "Comma",
            "Period", "Slash"]),
        (63, &["NumpadMultiply", "AltLeft", "Space"]),
        (79, &["Numpad7", "Numpad8", "Numpad9", "NumpadSubtract", "Numpad4", "Numpad5", "Numpad6",
            "NumpadAdd", "Numpad1", "Numpad2", "Numpad3", "Numpad0", "NumpadDecimal"]),
        (94, &["IntlBackslash"]),
    ];
    match native {
        97 => return Some("IntlRo"),
        106 => return Some("NumpadDivide"),
        129 => return Some("NumpadComma"),
        132 => return Some("IntlYen"),
        _ => {}
    }
    let (first, row) = ROWS.iter().rev().find(|(first, _)| *first <= native)?;
    let place = usize::try_from(native - first).ok()?;
    row.get(place).copied()
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;

    fn key(virtual_key: u8, native_key: u32, written: &str) -> KeyInput {
        KeyInput {
            pressed: true,
            repeat: false,
            virtual_key: virtual_key.into(),
            native_key,
            text: Some(written.to_owned()),
            written: Some(written.to_owned()),
            modifiers: Modifiers::default(),
        }
    }

    #[test]
    fn a_key_with_another_sign_than_the_american_one_is_said_in_full() {
        let said = foreign(&key(b'2', 11, "é"), "é").unwrap();
        assert_eq!(
            [&said["key"], &said["code"], &said["text"]],
            ["é", "Digit2", "é"]
        );
        assert_eq!(said["type"], "keyDown");
    }

    #[test]
    fn a_key_chromium_reads_well_goes_the_usual_way() {
        assert_eq!(foreign(&key(b'A', 24, "a"), "a"), None);
        assert_eq!(foreign(&key(b' ', 65, " "), " "), None);
        let shifted = KeyInput {
            modifiers: Modifiers {
                shift: true,
                ..Modifiers::default()
            },
            ..key(b'8', 17, "*")
        };
        assert_eq!(foreign(&shifted, "*"), None);
    }

    #[test]
    fn a_shortcut_says_its_key_and_types_nothing() {
        let shortcut = KeyInput {
            modifiers: Modifiers {
                control: true,
                shift: true,
                ..Modifiers::default()
            },
            ..key(0xbf, 60, "/")
        };
        let said = foreign(&shortcut, "").unwrap();
        assert_eq!(
            (&said["type"], &said["modifiers"]),
            (&json!("rawKeyDown"), &json!(10))
        );
    }

    #[test]
    fn the_american_keyboard_is_known_by_heart() {
        let signs = [
            (0xba, ";:"),
            (0xc0, "`~"),
            (0xdb, "[{"),
            (0xde, "'\""),
            (0x30, "0)"),
        ];
        for (virtual_key, both) in signs {
            assert_eq!(american(virtual_key, false), Some(&both[..1]));
            assert_eq!(american(virtual_key, true), Some(&both[1..]));
        }
        assert_eq!(american(0x6e, false), Some("."));
        assert_eq!((code(61), code(62), code(105)), (Some("Slash"), None, None));
    }
}
