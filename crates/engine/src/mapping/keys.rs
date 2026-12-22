//! Chromium wants a key stroke as a press, the characters it types, then a release.

use super::input::flags;
use super::layouts::foreign;
use cef::sys::cef_event_flags_t as Flag;
use cef::{KeyEvent, KeyEventType};
use serde_json::Value;
use solstice_application::ports::engine::{Buttons, KeyInput, Modifiers};

#[derive(Debug, Default)]
pub(crate) struct Stroke {
    pub(crate) events: Vec<KeyEvent>,
    /// Text a single character event cannot carry, to be inserted as a whole.
    pub(crate) insert: Option<String>,
    /// The same, for the developer tools, when these events would name the wrong key.
    pub(crate) foreign: Option<Value>,
}

pub(crate) fn stroke(input: &KeyInput) -> Stroke {
    let mut held = flags(input.modifiers, Buttons::default());
    if input.repeat {
        held |= Flag::EVENTFLAG_IS_REPEAT.0;
    }
    let base = KeyEvent {
        modifiers: held,
        windows_key_code: i32::from(input.virtual_key),
        native_key_code: i32::try_from(input.native_key).unwrap_or_default(),
        ..KeyEvent::default()
    };
    if !input.pressed {
        return Stroke {
            foreign: foreign(input, ""),
            events: vec![KeyEvent {
                type_: KeyEventType::KEYUP,
                ..base
            }],
            insert: None,
        };
    }

    let typed = input
        .text
        .as_deref()
        .map(|text| typed(text, input.modifiers))
        .unwrap_or_default();
    let mut units = typed.encode_utf16();
    let (first, second) = (units.next(), units.next());
    let mut stroke = Stroke {
        events: vec![KeyEvent {
            type_: KeyEventType::RAWKEYDOWN,
            character: first.unwrap_or_default(),
            unmodified_character: first.unwrap_or_default(),
            ..base.clone()
        }],
        insert: None,
        foreign: foreign(input, &typed).filter(|_| second.is_none()),
    };
    match (first, second) {
        (Some(unit), None) => stroke.events.push(KeyEvent {
            type_: KeyEventType::CHAR,
            character: unit,
            unmodified_character: unit,
            ..base
        }),
        (Some(_), Some(_)) => stroke.insert = Some(typed),
        _ => {}
    }
    stroke
}

/// What the page receives as typed text. A shortcut types nothing: `Ctrl+C` must not insert "c".
fn typed(text: &str, held: Modifiers) -> String {
    let enter = text == "\r" || text == "\n";
    // Alt alone starts a shortcut, except on macOS where it types symbols. Control and Alt
    // together are how some systems report AltGr.
    let shortcut = held.meta
        || (held.control && !held.alt)
        || (held.alt && !held.control && !cfg!(target_os = "macos"));
    match (enter, shortcut) {
        (true, false) => "\r".to_owned(),
        (true, true) if held.control => "\n".to_owned(),
        (_, true) => String::new(),
        (false, false) => text
            .chars()
            .filter(|character| !character.is_control())
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn key(text: Option<&str>, modifiers: Modifiers) -> KeyInput {
        KeyInput {
            pressed: true,
            repeat: false,
            virtual_key: 0x41,
            native_key: 38,
            text: text.map(str::to_owned),
            written: None,
            modifiers,
        }
    }

    fn kinds(stroke: &Stroke) -> Vec<KeyEventType> {
        stroke.events.iter().map(|event| event.type_).collect()
    }

    #[test]
    fn a_letter_is_a_press_followed_by_its_character() {
        let stroke = stroke(&key(Some("a"), Modifiers::default()));
        assert_eq!(
            kinds(&stroke),
            [KeyEventType::RAWKEYDOWN, KeyEventType::CHAR]
        );
        assert_eq!(stroke.events[1].character, u16::from(b'a'));
    }

    #[test]
    fn a_release_types_nothing() {
        let released = KeyInput {
            pressed: false,
            ..key(Some("a"), Modifiers::default())
        };
        assert_eq!(kinds(&stroke(&released)), [KeyEventType::KEYUP]);
    }

    #[test]
    fn a_shortcut_reaches_the_page_without_typing() {
        let control = Modifiers {
            control: true,
            ..Modifiers::default()
        };
        let stroke = stroke(&key(Some("c"), control));
        assert_eq!(kinds(&stroke), [KeyEventType::RAWKEYDOWN]);
        assert_eq!(stroke.events[0].modifiers, Flag::EVENTFLAG_CONTROL_DOWN.0);
    }

    #[test]
    fn a_symbol_typed_with_alt_gr_is_inserted() {
        let alt_gr = Modifiers {
            control: true,
            alt: true,
            ..Modifiers::default()
        };
        let stroke = stroke(&key(Some("€"), alt_gr));
        assert_eq!(
            kinds(&stroke),
            [KeyEventType::RAWKEYDOWN, KeyEventType::CHAR]
        );
    }

    #[test]
    fn enter_types_a_carriage_return_and_backspace_types_nothing() {
        let enter = stroke(&key(Some("\n"), Modifiers::default()));
        assert_eq!(enter.events[1].character, 13);
        let backspace = stroke(&key(Some("\u{8}"), Modifiers::default()));
        assert_eq!(kinds(&backspace), [KeyEventType::RAWKEYDOWN]);
    }

    #[test]
    fn text_longer_than_one_unit_is_inserted_as_a_whole() {
        let stroke = stroke(&key(Some("😀"), Modifiers::default()));
        assert_eq!(kinds(&stroke), [KeyEventType::RAWKEYDOWN]);
        assert_eq!(stroke.insert.as_deref(), Some("😀"));
    }

    #[test]
    fn a_held_key_is_marked_as_repeated() {
        let held = KeyInput {
            repeat: true,
            ..key(None, Modifiers::default())
        };
        assert_ne!(
            stroke(&held).events[0].modifiers & Flag::EVENTFLAG_IS_REPEAT.0,
            0
        );
    }

    proptest! {
        #[test]
        fn a_press_always_starts_with_the_key_itself(text in proptest::option::of(".{0,4}"),
                                                    held in any::<[bool; 4]>()) {
            let modifiers =
                Modifiers { shift: held[0], control: held[1], alt: held[2], meta: held[3] };
            let stroke = stroke(&key(text.as_deref(), modifiers));
            prop_assert_eq!(stroke.events[0].type_, KeyEventType::RAWKEYDOWN);
            prop_assert!(stroke.events.len() <= 2);
            prop_assert!(stroke.insert.is_none() || stroke.events.len() == 1);
        }
    }
}
