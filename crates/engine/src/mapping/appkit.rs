//! What `AppKit` says of a key beyond its code.
//!
//! On macOS Chromium turns our keys back into events of `AppKit` and reads them again. One without
//! any character is taken for a modifier whose state changed, and its release for a second press:
//! every key has to carry the character `AppKit` gives it.

use solstice_application::ports::engine::{KeyInput, Modifiers};

/// `AppKit` reserves this range of private characters for keys that type nothing.
const F1: u16 = 0xF704;
/// For a key without a character of its own: private as well, and without a meaning.
const NAMELESS: u16 = 0xF8FF;

/// The character of a key, whatever is held with it apart from Shift. `None` for a modifier.
pub(super) fn character(virtual_key: u16, shift: bool) -> Option<u16> {
    let ascii = |character: char| character as u16;
    Some(match virtual_key {
        0x10..=0x12 | 0x14 | 0x5B | 0x5C => return None,
        0x08 => 0x7F,
        0x09 | 0x0D | 0x1B | 0x20 | 0x30..=0x39 => virtual_key,
        0x0C => 0xF739,
        0x21 => 0xF72C,
        0x22 => 0xF72D,
        0x23 => 0xF72B,
        0x24 => 0xF729,
        0x25 => 0xF702,
        0x26 => 0xF700,
        0x27 => 0xF703,
        0x28 => 0xF701,
        0x2D => 0xF727,
        0x2E => 0xF728,
        0x41..=0x5A if shift => virtual_key,
        0x41..=0x5A => virtual_key + 0x20,
        0x60..=0x69 => virtual_key - 0x60 + 0x30,
        // Operators of the keypad follow the same order as in ASCII.
        0x6A..=0x6F => virtual_key - 0x6A + ascii('*'),
        0x70..=0x87 => F1 + (virtual_key - 0x70),
        0xBA => ascii(';'),
        0xBB => ascii('='),
        0xBC => ascii(','),
        0xBD => ascii('-'),
        0xBE => ascii('.'),
        0xBF => ascii('/'),
        0xC0 => ascii('`'),
        0xDB => ascii('['),
        0xDC => ascii('\\'),
        0xDD => ascii(']'),
        0xDE => ascii('\''),
        _ => NAMELESS,
    })
}

/// Keys held with Command are for the menus, except those that Chromium applies itself in a text.
pub(super) fn belongs_to_the_system(input: &KeyInput) -> bool {
    let command = Modifiers {
        meta: true,
        ..Modifiers::default()
    };
    let styles_text = matches!(input.virtual_key, 0x42 | 0x49) && input.modifiers == command;
    input.modifiers.meta && !styles_text
}
