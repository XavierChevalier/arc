//! Chromium wants a key stroke as a press, the characters it types, then a release.

use super::appkit;
use super::input::flags;
use super::layouts::foreign;
use crate::strings::int;
use cef::sys::cef_event_flags_t as Flag;
use cef::{KeyEvent, KeyEventType};
use serde_json::Value;
use solstice_application::ports::engine::{Buttons, KeyInput, Modifiers};
use solstice_domain::shortcuts::Platform;

#[derive(Debug, Default)]
pub(crate) struct Stroke {
    pub(crate) events: Vec<KeyEvent>,
    /// Text a single character event cannot carry, to be inserted as a whole.
    pub(crate) insert: Option<String>,
    /// The same, for the developer tools, when these events would name the wrong key.
    pub(crate) foreign: Option<Value>,
}

pub(crate) fn stroke(input: &KeyInput, platform: Platform) -> Stroke {
    let typed = match &input.text {
        Some(text) if input.pressed => typed(text, input.modifiers, platform),
        _ => String::new(),
    };
    let mut units = typed.encode_utf16();
    let only = match (units.next(), units.next()) {
        (Some(unit), None) => Some(unit),
        _ => None,
    };
    let key = event(input, only, platform);
    if !input.pressed {
        return Stroke {
            foreign: foreign(input, ""),
            events: vec![KeyEvent {
                type_: KeyEventType::KEYUP,
                ..key
            }],
            insert: None,
        };
    }
    let mut events = vec![KeyEvent {
        type_: KeyEventType::RAWKEYDOWN,
        ..key.clone()
    }];
    if only.is_some() {
        events.push(KeyEvent {
            type_: KeyEventType::CHAR,
            ..key
        });
    }
    Stroke {
        foreign: foreign(input, &typed).filter(|_| only.is_some() || typed.is_empty()),
        events,
        insert: (only.is_none() && !typed.is_empty()).then_some(typed),
    }
}

/// What the press, the character and the release have in common.
fn event(input: &KeyInput, typed: Option<u16>, platform: Platform) -> KeyEvent {
    let mut held = flags(input.modifiers, Buttons::default());
    if input.repeat {
        held |= Flag::EVENTFLAG_IS_REPEAT.0;
    }
    // Systems report the modifiers as they were before the key, pages expect them after it. On
    // macOS Chromium even tells the press of a modifier from its release this way.
    if let Some(own) = own_flag(input.virtual_key) {
        held = if input.pressed {
            held | own
        } else {
            held & !own
        };
    }
    let (character, unmodified) = match platform {
        Platform::Linux => (typed, typed),
        Platform::MacOs => {
            let alone = appkit::character(input.virtual_key, input.modifiers.shift);
            (typed.or(alone), alone)
        }
    };
    KeyEvent {
        modifiers: held,
        windows_key_code: i32::from(input.virtual_key),
        native_key_code: i32::try_from(input.native_key).unwrap_or_default(),
        is_system_key: int(platform == Platform::MacOs && appkit::belongs_to_the_system(input)),
        character: character.unwrap_or_default(),
        unmodified_character: unmodified.unwrap_or_default(),
        ..KeyEvent::default()
    }
}

fn own_flag(virtual_key: u16) -> Option<u32> {
    let flag = match virtual_key {
        0x10 => Flag::EVENTFLAG_SHIFT_DOWN,
        0x11 => Flag::EVENTFLAG_CONTROL_DOWN,
        0x12 => Flag::EVENTFLAG_ALT_DOWN,
        0x5B | 0x5C => Flag::EVENTFLAG_COMMAND_DOWN,
        _ => return None,
    };
    Some(flag.0)
}

/// What the page receives as typed text. A shortcut types nothing: `Ctrl+C` must not insert "c".
fn typed(text: &str, held: Modifiers, platform: Platform) -> String {
    let enter = text == "\r" || text == "\n";
    // Alt alone starts a shortcut, except on macOS where it types symbols. Control and Alt
    // together are how some systems report AltGr.
    let shortcut = held.meta
        || (held.control && !held.alt)
        || (held.alt && !held.control && platform != Platform::MacOs);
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
        let stroke = stroke(&key(Some("a"), Modifiers::default()), Platform::Linux);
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
        assert_eq!(
            kinds(&stroke(&released, Platform::Linux)),
            [KeyEventType::KEYUP]
        );
    }

    #[test]
    fn a_shortcut_reaches_the_page_without_typing() {
        let control = Modifiers {
            control: true,
            ..Modifiers::default()
        };
        let stroke = stroke(&key(Some("c"), control), Platform::Linux);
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
        let stroke = stroke(&key(Some("€"), alt_gr), Platform::Linux);
        assert_eq!(
            kinds(&stroke),
            [KeyEventType::RAWKEYDOWN, KeyEventType::CHAR]
        );
    }

    #[test]
    fn enter_types_a_carriage_return_and_backspace_types_nothing() {
        let enter = stroke(&key(Some("\n"), Modifiers::default()), Platform::Linux);
        assert_eq!(enter.events[1].character, 13);
        let backspace = stroke(&key(Some("\u{8}"), Modifiers::default()), Platform::Linux);
        assert_eq!(kinds(&backspace), [KeyEventType::RAWKEYDOWN]);
    }

    #[test]
    fn text_longer_than_one_unit_is_inserted_as_a_whole() {
        let stroke = stroke(&key(Some("😀"), Modifiers::default()), Platform::Linux);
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
            stroke(&held, Platform::Linux).events[0].modifiers & Flag::EVENTFLAG_IS_REPEAT.0,
            0
        );
    }

    /// A key on a Mac: Chromium makes an event of `AppKit` of each of ours, and reads it again.
    fn on_a_mac(virtual_key: u16, pressed: bool, modifiers: Modifiers) -> Stroke {
        let input = KeyInput {
            pressed,
            virtual_key,
            ..key(None, modifiers)
        };
        stroke(&input, Platform::MacOs)
    }

    const COMMAND: Modifiers = Modifiers {
        shift: false,
        control: false,
        alt: false,
        meta: true,
    };

    #[test]
    fn on_a_mac_a_release_is_not_mistaken_for_the_change_of_a_modifier() {
        let released = on_a_mac(0x56, false, COMMAND);
        assert_eq!(kinds(&released), [KeyEventType::KEYUP]);
        assert_eq!(released.events[0].character, u16::from(b'v'));
        assert_eq!(released.events[0].unmodified_character, u16::from(b'v'));
    }

    #[test]
    fn on_a_mac_keys_that_type_nothing_carry_the_character_of_appkit() {
        let characters = [
            (0x08, 0x7F),
            (0x1B, 0x1B),
            (0x25, 0xF702),
            (0x26, 0xF700),
            (0x2E, 0xF728),
            (0x70, 0xF704),
            (0x7B, 0xF70F),
            (0x6B, u16::from(b'+')),
            (0x6F, u16::from(b'/')),
        ];
        for (virtual_key, character) in characters {
            let stroke = on_a_mac(virtual_key, true, Modifiers::default());
            assert_eq!(kinds(&stroke), [KeyEventType::RAWKEYDOWN]);
            assert_eq!(stroke.events[0].character, character, "{virtual_key:#x}");
        }
    }

    #[test]
    fn on_a_mac_a_symbol_typed_with_option_remembers_its_key() {
        let option = Modifiers {
            alt: true,
            ..Modifiers::default()
        };
        let stroke = stroke(&key(Some("å"), option), Platform::MacOs);
        assert_eq!(
            kinds(&stroke),
            [KeyEventType::RAWKEYDOWN, KeyEventType::CHAR]
        );
        for event in &stroke.events {
            assert_eq!(event.character, 0xE5);
            assert_eq!(event.unmodified_character, u16::from(b'a'));
        }
    }

    #[test]
    fn on_a_mac_a_key_with_command_is_for_the_system_except_what_styles_a_text() {
        let system = |virtual_key, modifiers| {
            on_a_mac(virtual_key, true, modifiers).events[0].is_system_key != 0
        };
        assert!(system(0x25, COMMAND));
        assert!(!system(0x25, Modifiers::default()));
        assert!(!system(0x42, COMMAND));
        let shifted = Modifiers {
            shift: true,
            ..COMMAND
        };
        assert!(system(0x42, shifted));
    }

    #[test]
    fn a_modifier_counts_itself_when_pressed_and_no_longer_when_released() {
        for platform in [Platform::MacOs, Platform::Linux] {
            // As systems say it: the state before the key.
            let press = KeyInput {
                virtual_key: 0x5B,
                ..key(None, Modifiers::default())
            };
            let release = KeyInput {
                pressed: false,
                modifiers: COMMAND,
                ..press.clone()
            };
            let command = Flag::EVENTFLAG_COMMAND_DOWN.0;
            assert_eq!(stroke(&press, platform).events[0].modifiers, command);
            assert_eq!(stroke(&release, platform).events[0].modifiers, 0);
        }
    }

    proptest! {
        #[test]
        fn on_a_mac_only_modifiers_have_no_character(virtual_key in any::<u16>(),
                                                     pressed in any::<bool>(),
                                                     held in any::<[bool; 4]>()) {
            let modifiers =
                Modifiers { shift: held[0], control: held[1], alt: held[2], meta: held[3] };
            let is_modifier = matches!(virtual_key, 0x10..=0x12 | 0x14 | 0x5B | 0x5C);
            for event in on_a_mac(virtual_key, pressed, modifiers).events {
                prop_assert_eq!(event.unmodified_character == 0, is_modifier);
            }
        }

        #[test]
        fn a_press_always_starts_with_the_key_itself(text in proptest::option::of(".{0,4}"),
                                                    held in any::<[bool; 4]>()) {
            let modifiers =
                Modifiers { shift: held[0], control: held[1], alt: held[2], meta: held[3] };
            let stroke = stroke(&key(text.as_deref(), modifiers), Platform::Linux);
            prop_assert_eq!(stroke.events[0].type_, KeyEventType::RAWKEYDOWN);
            prop_assert!(stroke.events.len() <= 2);
            prop_assert!(stroke.insert.is_none() || stroke.events.len() == 1);
        }
    }
}
