//! From the keys of winit to those of the toolkit, of shortcuts and of pages.

use super::key_codes::{function_key, us_character, virtual_key};
use solstice_application::ports::engine;
use solstice_domain::shortcuts;
use solstice_ui::input::{Key, KeyInput, Modifiers, NativeKey};
use winit::event::KeyEvent;
use winit::keyboard::{self, ModifiersState, NamedKey, PhysicalKey};
use winit::platform::modifier_supplement::KeyEventExtModifierSupplement;
use winit::platform::scancode::PhysicalKeyExtScancode;

/// Chromium on Linux counts keys as X11 does, which starts 8 later than the kernel.
const NATIVE_OFFSET: u32 = if cfg!(target_os = "macos") { 0 } else { 8 };

pub(super) fn modifiers(state: ModifiersState) -> Modifiers {
    Modifiers {
        shift: state.shift_key(),
        control: state.control_key(),
        alt: state.alt_key(),
        meta: state.super_key(),
    }
}

pub(super) fn key_input(event: &KeyEvent, modifiers: Modifiers) -> KeyInput {
    let position = event.physical_key;
    KeyInput {
        key: key(&event.logical_key),
        text: event
            .text
            .as_deref()
            .and_then(|text| typed_text(text, modifiers)),
        modifiers,
        repeat: event.repeat,
        native: NativeKey {
            virtual_key: virtual_key(&event.key_without_modifiers(), position),
            scan_code: position
                .to_scancode()
                .map_or(0, |code| code + NATIVE_OFFSET),
        },
    }
}

fn key(key: &keyboard::Key) -> Key {
    match key {
        keyboard::Key::Character(text) if text == " " => Key::Space,
        keyboard::Key::Character(text) => Key::Character(text.to_string()),
        keyboard::Key::Named(name) => named_key(*name),
        keyboard::Key::Dead(_) | keyboard::Key::Unidentified(_) => Key::Other,
    }
}

fn named_key(name: NamedKey) -> Key {
    match name {
        NamedKey::Enter => Key::Enter,
        NamedKey::Tab => Key::Tab,
        NamedKey::Space => Key::Space,
        NamedKey::Escape => Key::Escape,
        NamedKey::Backspace => Key::Backspace,
        NamedKey::Delete => Key::Delete,
        NamedKey::Insert => Key::Insert,
        NamedKey::ArrowUp => Key::ArrowUp,
        NamedKey::ArrowDown => Key::ArrowDown,
        NamedKey::ArrowLeft => Key::ArrowLeft,
        NamedKey::ArrowRight => Key::ArrowRight,
        NamedKey::Home => Key::Home,
        NamedKey::End => Key::End,
        NamedKey::PageUp => Key::PageUp,
        NamedKey::PageDown => Key::PageDown,
        NamedKey::ContextMenu => Key::ContextMenu,
        other => function_key(other).map_or(Key::Other, Key::Function),
    }
}

/// `None` for shortcuts and for keys that act rather than type.
fn typed_text(text: &str, modifiers: Modifiers) -> Option<String> {
    // On macOS, Option types symbols.
    let alt_is_shortcut = modifiers.alt && !cfg!(target_os = "macos");
    let types = !modifiers.control
        && !modifiers.meta
        && !alt_is_shortcut
        && !text.is_empty()
        && !text.chars().any(char::is_control);
    types.then(|| text.to_owned())
}

/// The key as the shortcuts of the browser see it; `None` for a modifier alone.
pub fn shortcut_press(input: &KeyInput) -> Option<shortcuts::KeyPress> {
    let Modifiers {
        shift,
        control,
        alt,
        meta,
    } = input.modifiers;
    let base = input
        .native
        .scan_code
        .checked_sub(NATIVE_OFFSET)
        .and_then(|code| us_character(PhysicalKey::from_scancode(code)))
        .and_then(shortcuts::Key::typing);
    Some(shortcuts::KeyPress {
        modifiers: shortcuts::Modifiers {
            control,
            alt,
            shift,
            meta,
        },
        key: shortcut_key(&input.key).or(base)?,
        base,
    })
}

fn shortcut_key(key: &Key) -> Option<shortcuts::Key> {
    Some(match key {
        Key::Character(text) => shortcuts::Key::typing(text.chars().next()?)?,
        Key::Enter => shortcuts::Key::Enter,
        Key::Tab => shortcuts::Key::Tab,
        Key::Space => shortcuts::Key::Space,
        Key::Escape => shortcuts::Key::Escape,
        Key::Backspace => shortcuts::Key::Backspace,
        Key::Delete => shortcuts::Key::Delete,
        Key::ArrowUp => shortcuts::Key::Up,
        Key::ArrowDown => shortcuts::Key::Down,
        Key::ArrowLeft => shortcuts::Key::Left,
        Key::ArrowRight => shortcuts::Key::Right,
        Key::Home => shortcuts::Key::Home,
        Key::End => shortcuts::Key::End,
        Key::PageUp => shortcuts::Key::PageUp,
        Key::PageDown => shortcuts::Key::PageDown,
        Key::Function(number) => shortcuts::Key::Function(*number),
        Key::Insert | Key::ContextMenu | Key::Other => return None,
    })
}

/// The key as a page receives it.
pub fn page_key(input: &KeyInput, pressed: bool) -> engine::KeyInput {
    engine::KeyInput {
        pressed,
        repeat: input.repeat,
        virtual_key: input.native.virtual_key,
        native_key: input.native.scan_code,
        // Chromium submits forms and breaks lines on the character, not on the key.
        text: match input.key {
            Key::Enter => Some("\r".into()),
            _ => input.text.clone(),
        },
        written: match &input.key {
            Key::Character(written) => Some(written.clone()),
            _ => None,
        },
        modifiers: page_modifiers(input.modifiers),
    }
}

pub const fn page_modifiers(modifiers: Modifiers) -> engine::Modifiers {
    engine::Modifiers {
        shift: modifiers.shift,
        control: modifiers.control,
        alt: modifiers.alt,
        meta: modifiers.meta,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use winit::keyboard::KeyCode;

    fn pressed(key: Key, position: KeyCode, modifiers: Modifiers) -> KeyInput {
        let native = NativeKey {
            virtual_key: 0,
            scan_code: position.to_scancode().unwrap() + NATIVE_OFFSET,
        };
        KeyInput {
            native,
            ..KeyInput::new((modifiers, key))
        }
    }

    #[test]
    fn printable_keys_keep_their_character() {
        assert_eq!(
            key(&keyboard::Key::Character("é".into())),
            Key::Character("é".into())
        );
        assert_eq!(key(&keyboard::Key::Named(NamedKey::Space)), Key::Space);
        assert_eq!(key(&keyboard::Key::Named(NamedKey::F5)), Key::Function(5));
        assert_eq!(key(&keyboard::Key::Dead(Some('^'))), Key::Other);
    }

    #[test]
    fn shortcuts_and_editing_keys_type_nothing() {
        assert_eq!(typed_text("a", Modifiers::SHIFT), Some("a".into()));
        assert_eq!(typed_text("c", Modifiers::CONTROL), None);
        assert_eq!(typed_text("c", Modifiers::META), None);
        for control in ["\r", "\u{8}", "\u{1b}", "\t"] {
            assert_eq!(typed_text(control, Modifiers::NONE), None);
        }
    }

    #[test]
    fn a_shortcut_also_carries_the_letter_of_a_us_keyboard() {
        // Ctrl+C on a Russian layout.
        let copy = pressed(Key::from('с'), KeyCode::KeyC, Modifiers::CONTROL);
        let press = shortcut_press(&copy).unwrap();
        assert_eq!(press.base, Some(shortcuts::Key::Char('C')));
        assert!(press.modifiers.control);
    }

    #[test]
    fn a_dead_key_is_still_a_shortcut_by_its_place() {
        let press = pressed(Key::Other, KeyCode::BracketLeft, Modifiers::META);
        let press = shortcut_press(&press).unwrap();
        assert_eq!(press.key, shortcuts::Key::Char('['));
    }

    #[test]
    fn a_modifier_alone_is_not_a_shortcut() {
        let press = pressed(Key::Other, KeyCode::ControlLeft, Modifiers::CONTROL);
        assert_eq!(shortcut_press(&press), None);
    }

    #[test]
    fn a_page_hears_what_is_written_on_the_key_even_in_a_shortcut() {
        let press = pressed(Key::from('é'), KeyCode::Digit2, Modifiers::CONTROL);
        for is_pressed in [true, false] {
            assert_eq!(page_key(&press, is_pressed).written.as_deref(), Some("é"));
        }
    }

    #[test]
    fn enter_types_a_line_break_in_pages_only() {
        let enter = pressed(Key::Enter, KeyCode::Enter, Modifiers::NONE);
        assert_eq!(enter.text, None);
        assert_eq!(page_key(&enter, true).text.as_deref(), Some("\r"));
    }
}
