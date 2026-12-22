//! Windows virtual key codes, the vocabulary Chromium speaks on every platform.

use winit::keyboard::{Key, KeyCode, NamedKey, PhysicalKey};

/// Keys that do the same thing wherever they are on the keyboard.
const NAMED: &[(NamedKey, u16)] = &[
    (NamedKey::Backspace, 0x08),
    (NamedKey::Tab, 0x09),
    (NamedKey::Clear, 0x0C),
    (NamedKey::Enter, 0x0D),
    (NamedKey::Shift, 0x10),
    (NamedKey::Control, 0x11),
    (NamedKey::Alt, 0x12),
    (NamedKey::AltGraph, 0x12),
    (NamedKey::Pause, 0x13),
    (NamedKey::CapsLock, 0x14),
    (NamedKey::Escape, 0x1B),
    (NamedKey::Convert, 0x1C),
    (NamedKey::NonConvert, 0x1D),
    (NamedKey::Space, 0x20),
    (NamedKey::PageUp, 0x21),
    (NamedKey::PageDown, 0x22),
    (NamedKey::End, 0x23),
    (NamedKey::Home, 0x24),
    (NamedKey::ArrowLeft, 0x25),
    (NamedKey::ArrowUp, 0x26),
    (NamedKey::ArrowRight, 0x27),
    (NamedKey::ArrowDown, 0x28),
    (NamedKey::PrintScreen, 0x2C),
    (NamedKey::Insert, 0x2D),
    (NamedKey::Delete, 0x2E),
    (NamedKey::Help, 0x2F),
    (NamedKey::Super, 0x5B),
    (NamedKey::ContextMenu, 0x5D),
    (NamedKey::NumLock, 0x90),
    (NamedKey::ScrollLock, 0x91),
    (NamedKey::BrowserBack, 0xA6),
    (NamedKey::BrowserForward, 0xA7),
    (NamedKey::BrowserRefresh, 0xA8),
    (NamedKey::BrowserStop, 0xA9),
    (NamedKey::BrowserSearch, 0xAA),
    (NamedKey::BrowserFavorites, 0xAB),
    (NamedKey::BrowserHome, 0xAC),
    (NamedKey::AudioVolumeMute, 0xAD),
    (NamedKey::AudioVolumeDown, 0xAE),
    (NamedKey::AudioVolumeUp, 0xAF),
    (NamedKey::MediaTrackNext, 0xB0),
    (NamedKey::MediaTrackPrevious, 0xB1),
    (NamedKey::MediaStop, 0xB2),
    (NamedKey::MediaPlayPause, 0xB3),
];

const FUNCTION_KEYS: [NamedKey; 24] = [
    NamedKey::F1,
    NamedKey::F2,
    NamedKey::F3,
    NamedKey::F4,
    NamedKey::F5,
    NamedKey::F6,
    NamedKey::F7,
    NamedKey::F8,
    NamedKey::F9,
    NamedKey::F10,
    NamedKey::F11,
    NamedKey::F12,
    NamedKey::F13,
    NamedKey::F14,
    NamedKey::F15,
    NamedKey::F16,
    NamedKey::F17,
    NamedKey::F18,
    NamedKey::F19,
    NamedKey::F20,
    NamedKey::F21,
    NamedKey::F22,
    NamedKey::F23,
    NamedKey::F24,
];
const F1: u16 = 0x70;

/// Typing keys where a US keyboard has them, with the code Windows gives them there.
const POSITIONS: &[(KeyCode, u16)] = &[
    (KeyCode::Digit0, 0x30),
    (KeyCode::Digit1, 0x31),
    (KeyCode::Digit2, 0x32),
    (KeyCode::Digit3, 0x33),
    (KeyCode::Digit4, 0x34),
    (KeyCode::Digit5, 0x35),
    (KeyCode::Digit6, 0x36),
    (KeyCode::Digit7, 0x37),
    (KeyCode::Digit8, 0x38),
    (KeyCode::Digit9, 0x39),
    (KeyCode::KeyA, 0x41),
    (KeyCode::KeyB, 0x42),
    (KeyCode::KeyC, 0x43),
    (KeyCode::KeyD, 0x44),
    (KeyCode::KeyE, 0x45),
    (KeyCode::KeyF, 0x46),
    (KeyCode::KeyG, 0x47),
    (KeyCode::KeyH, 0x48),
    (KeyCode::KeyI, 0x49),
    (KeyCode::KeyJ, 0x4A),
    (KeyCode::KeyK, 0x4B),
    (KeyCode::KeyL, 0x4C),
    (KeyCode::KeyM, 0x4D),
    (KeyCode::KeyN, 0x4E),
    (KeyCode::KeyO, 0x4F),
    (KeyCode::KeyP, 0x50),
    (KeyCode::KeyQ, 0x51),
    (KeyCode::KeyR, 0x52),
    (KeyCode::KeyS, 0x53),
    (KeyCode::KeyT, 0x54),
    (KeyCode::KeyU, 0x55),
    (KeyCode::KeyV, 0x56),
    (KeyCode::KeyW, 0x57),
    (KeyCode::KeyX, 0x58),
    (KeyCode::KeyY, 0x59),
    (KeyCode::KeyZ, 0x5A),
    (KeyCode::Numpad0, 0x60),
    (KeyCode::Numpad1, 0x61),
    (KeyCode::Numpad2, 0x62),
    (KeyCode::Numpad3, 0x63),
    (KeyCode::Numpad4, 0x64),
    (KeyCode::Numpad5, 0x65),
    (KeyCode::Numpad6, 0x66),
    (KeyCode::Numpad7, 0x67),
    (KeyCode::Numpad8, 0x68),
    (KeyCode::Numpad9, 0x69),
    (KeyCode::NumpadMultiply, 0x6A),
    (KeyCode::NumpadAdd, 0x6B),
    (KeyCode::NumpadComma, 0x6C),
    (KeyCode::NumpadSubtract, 0x6D),
    (KeyCode::NumpadDecimal, 0x6E),
    (KeyCode::NumpadDivide, 0x6F),
    (KeyCode::NumpadEqual, 0xBB),
    (KeyCode::Semicolon, 0xBA),
    (KeyCode::Equal, 0xBB),
    (KeyCode::Comma, 0xBC),
    (KeyCode::Minus, 0xBD),
    (KeyCode::Period, 0xBE),
    (KeyCode::Slash, 0xBF),
    (KeyCode::Backquote, 0xC0),
    (KeyCode::BracketLeft, 0xDB),
    (KeyCode::Backslash, 0xDC),
    (KeyCode::IntlYen, 0xDC),
    (KeyCode::BracketRight, 0xDD),
    (KeyCode::Quote, 0xDE),
    (KeyCode::IntlBackslash, 0xE2),
    (KeyCode::IntlRo, 0xE2),
];

const PUNCTUATION: &[(char, u16)] = &[
    (';', 0xBA),
    ('=', 0xBB),
    (',', 0xBC),
    ('-', 0xBD),
    ('.', 0xBE),
    ('/', 0xBF),
    ('`', 0xC0),
    ('[', 0xDB),
    ('\\', 0xDC),
    (']', 0xDD),
    ('\'', 0xDE),
];

/// The code of a key; 0 when Windows has none.
///
/// `unmodified` is what the key types alone on the layout of the user. Codes follow the letters
/// (the A of a French keyboard is 0x41 although a US one has Q there), except for the digit row
/// and the keypad, which keep the code of their digit whatever they type.
pub(super) fn virtual_key(unmodified: &Key, position: PhysicalKey) -> u16 {
    let by_position = match position {
        PhysicalKey::Code(code) => find(POSITIONS, &code),
        PhysicalKey::Unidentified(_) => None,
    };
    let code = match unmodified {
        Key::Named(name) => function_key(*name)
            .map(|number| F1 + u16::from(number) - 1)
            .or_else(|| find(NAMED, name)),
        Key::Character(text) if !by_position.is_some_and(is_digit) => {
            single(text).and_then(code_of_character)
        }
        _ => None,
    };
    code.or(by_position).unwrap_or(0)
}

/// 1 for F1.
pub(super) fn function_key(name: NamedKey) -> Option<u8> {
    let index = FUNCTION_KEYS.iter().position(|key| *key == name)?;
    u8::try_from(index + 1).ok()
}

/// What the key at this place types on a US keyboard, without modifiers. Nothing for the keypad.
pub(crate) fn us_character(position: PhysicalKey) -> Option<char> {
    let PhysicalKey::Code(position) = position else {
        return None;
    };
    let code = find(POSITIONS, &position)?;
    match code {
        0x30..=0x39 => char::from_digit(u32::from(code) - 0x30, 10),
        0x41..=0x5A => char::from_u32(u32::from(code) + 0x20),
        _ => PUNCTUATION
            .iter()
            .find(|(_, other)| *other == code)
            .map(|(character, _)| *character),
    }
}

/// The digit row, and the whole keypad with its operators.
const fn is_digit(code: u16) -> bool {
    matches!(code, 0x30..=0x39 | 0x60..=0x6F)
}

fn code_of_character(character: char) -> Option<u16> {
    let upper = character.to_ascii_uppercase();
    if upper.is_ascii_uppercase() {
        return u8::try_from(upper).ok().map(u16::from);
    }
    find(PUNCTUATION, &character)
}

fn single(text: &str) -> Option<char> {
    let mut characters = text.chars();
    characters.next().filter(|_| characters.next().is_none())
}

fn find<K: PartialEq, V: Copy>(table: &[(K, V)], wanted: &K) -> Option<V> {
    table
        .iter()
        .find(|(key, _)| key == wanted)
        .map(|(_, value)| *value)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn typed(text: &str, position: KeyCode) -> u16 {
        virtual_key(&Key::Character(text.into()), PhysicalKey::Code(position))
    }

    #[test]
    fn letters_follow_the_layout() {
        assert_eq!(typed("a", KeyCode::KeyA), 0x41);
        // The A of a French keyboard.
        assert_eq!(typed("a", KeyCode::KeyQ), 0x41);
        assert_eq!(typed("m", KeyCode::Semicolon), 0x4D);
        assert_eq!(typed(",", KeyCode::KeyM), 0xBC);
    }

    #[test]
    fn the_digit_row_keeps_its_digits() {
        // Without Shift, a French keyboard types these.
        assert_eq!(typed("&", KeyCode::Digit1), 0x31);
        assert_eq!(typed("-", KeyCode::Digit6), 0x36);
    }

    #[test]
    fn keys_without_latin_letter_are_known_by_their_place() {
        assert_eq!(typed("с", KeyCode::KeyC), 0x43);
        assert_eq!(typed("é", KeyCode::Slash), 0xBF);
    }

    #[test]
    fn the_keypad_is_told_apart_from_the_digit_row() {
        assert_eq!(typed("1", KeyCode::Numpad1), 0x61);
        assert_eq!(typed("-", KeyCode::NumpadSubtract), 0x6D);
        // Without number lock it moves the cursor.
        let end = virtual_key(
            &Key::Named(NamedKey::End),
            PhysicalKey::Code(KeyCode::Numpad1),
        );
        assert_eq!(end, 0x23);
    }

    #[test]
    fn a_remapped_key_is_what_the_user_made_it() {
        let code = virtual_key(
            &Key::Named(NamedKey::Escape),
            PhysicalKey::Code(KeyCode::CapsLock),
        );
        assert_eq!(code, 0x1B);
    }

    #[test]
    fn function_keys_follow_each_other() {
        for (name, code) in [
            (NamedKey::F1, 0x70),
            (NamedKey::F12, 0x7B),
            (NamedKey::F24, 0x87),
        ] {
            let key = virtual_key(&Key::Named(name), PhysicalKey::Code(KeyCode::F1));
            assert_eq!(key, code);
        }
    }

    #[test]
    fn places_have_the_character_of_a_us_keyboard() {
        let character = |code| us_character(PhysicalKey::Code(code));
        assert_eq!(character(KeyCode::KeyQ), Some('q'));
        assert_eq!(character(KeyCode::Digit7), Some('7'));
        assert_eq!(character(KeyCode::BracketLeft), Some('['));
        assert_eq!(character(KeyCode::Numpad7), None);
        assert_eq!(character(KeyCode::ShiftLeft), None);
    }
}
