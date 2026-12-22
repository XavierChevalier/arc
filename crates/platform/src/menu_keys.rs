//! The keys that the menu bar shows, and would take from the window.
//!
//! `AppKit` offers a key held with Command to the menus before the window hears of it. The keys of
//! our own entries are better left to the window: a page may use Command and Z itself, the
//! settings record shortcuts, and the switcher of tabs waits for the keys to be released.

use crate::input::us_character;
use solstice_application::ports::engine::EditCommand;
use solstice_application::ports::system::{Menu, MenuEntry, SystemItem};
use solstice_domain::shortcuts::{Key, KeyPress, Modifiers, Shortcut};
use winit::keyboard::{KeyCode, PhysicalKey};

/// The shortcuts of the entries that the window can answer to by itself.
pub(crate) fn shortcuts(menus: &[Menu]) -> Vec<Shortcut> {
    let entries = menus.iter().flat_map(|menu| &menu.entries);
    entries.flat_map(shortcuts_of).collect()
}

fn shortcuts_of(entry: &MenuEntry) -> Vec<Shortcut> {
    match entry {
        MenuEntry::Action { shortcut, .. } => shortcut.iter().copied().collect(),
        MenuEntry::System {
            item: SystemItem::Edit(command),
            ..
        } => editing(*command).into_iter().collect(),
        MenuEntry::Submenu(menu) => shortcuts(std::slice::from_ref(menu)),
        MenuEntry::System { .. } | MenuEntry::Separator => Vec::new(),
    }
}

/// The keys that every application of macOS uses, when the window understands them.
fn editing(command: EditCommand) -> Option<Shortcut> {
    let letter = match command {
        EditCommand::Undo | EditCommand::Redo => 'Z',
        EditCommand::Cut => 'X',
        EditCommand::Copy => 'C',
        EditCommand::Paste => 'V',
        EditCommand::SelectAll => 'A',
        // Four keys at once, which only the menu knows.
        EditCommand::PasteAsPlainText | EditCommand::Delete => return None,
    };
    Some(Shortcut {
        modifiers: Modifiers {
            meta: true,
            shift: command == EditCommand::Redo,
            ..Modifiers::default()
        },
        key: Key::Char(letter),
    })
}

/// A key as `AppKit` reports it: its place, and what it types without the modifiers except Shift.
pub(crate) fn press(
    position: PhysicalKey,
    typed: Option<char>,
    modifiers: Modifiers,
) -> Option<KeyPress> {
    let base = us_character(position).and_then(Key::typing);
    let typed = || typed.and_then(Key::typing);
    Some(KeyPress {
        modifiers,
        key: named(position).or_else(typed).or(base)?,
        base,
    })
}

/// Keys that mean the same on every layout.
fn named(position: PhysicalKey) -> Option<Key> {
    let PhysicalKey::Code(code) = position else {
        return None;
    };
    Some(match code {
        KeyCode::Backspace => Key::Backspace,
        KeyCode::Delete => Key::Delete,
        KeyCode::ArrowDown => Key::Down,
        KeyCode::End => Key::End,
        KeyCode::Enter | KeyCode::NumpadEnter => Key::Enter,
        KeyCode::Escape => Key::Escape,
        KeyCode::Home => Key::Home,
        KeyCode::ArrowLeft => Key::Left,
        KeyCode::PageDown => Key::PageDown,
        KeyCode::PageUp => Key::PageUp,
        KeyCode::ArrowRight => Key::Right,
        KeyCode::Space => Key::Space,
        KeyCode::Tab => Key::Tab,
        KeyCode::ArrowUp => Key::Up,
        KeyCode::F1 => Key::Function(1),
        KeyCode::F2 => Key::Function(2),
        KeyCode::F3 => Key::Function(3),
        KeyCode::F4 => Key::Function(4),
        KeyCode::F5 => Key::Function(5),
        KeyCode::F6 => Key::Function(6),
        KeyCode::F7 => Key::Function(7),
        KeyCode::F8 => Key::Function(8),
        KeyCode::F9 => Key::Function(9),
        KeyCode::F10 => Key::Function(10),
        KeyCode::F11 => Key::Function(11),
        KeyCode::F12 => Key::Function(12),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use solstice_application::ports::system::MenuRole;
    use solstice_domain::shortcuts::Platform;

    const COMMAND: Modifiers = Modifiers {
        meta: true,
        control: false,
        alt: false,
        shift: false,
    };

    fn shortcut(text: &str) -> Shortcut {
        Shortcut::parse(text, Platform::MacOs).unwrap()
    }

    fn action(keys: Option<&str>) -> MenuEntry {
        MenuEntry::Action {
            id: String::new(),
            label: String::new(),
            shortcut: keys.map(shortcut),
            enabled: true,
            checked: None,
        }
    }

    fn system(item: SystemItem) -> MenuEntry {
        MenuEntry::System {
            item,
            label: String::new(),
        }
    }

    fn menu(entries: Vec<MenuEntry>) -> Menu {
        Menu {
            title: String::new(),
            role: MenuRole::Ordinary,
            entries,
        }
    }

    #[test]
    fn the_keys_of_our_entries_are_found_in_nested_menus_too() {
        let nested = MenuEntry::Submenu(menu(vec![action(Some("Cmd+1"))]));
        let bar = [menu(vec![
            action(Some("Cmd+T")),
            MenuEntry::Separator,
            action(None),
            nested,
        ])];
        assert_eq!(shortcuts(&bar), [shortcut("Cmd+T"), shortcut("Cmd+1")]);
    }

    #[test]
    fn the_window_edits_its_own_text() {
        let commands = [
            EditCommand::Undo,
            EditCommand::Redo,
            EditCommand::Cut,
            EditCommand::Copy,
            EditCommand::Paste,
            EditCommand::PasteAsPlainText,
            EditCommand::SelectAll,
        ];
        let entries = commands.map(|command| system(SystemItem::Edit(command)));
        let bar = [menu(entries.to_vec())];
        let expected = ["Cmd+Z", "Cmd+Shift+Z", "Cmd+X", "Cmd+C", "Cmd+V", "Cmd+A"];
        assert_eq!(shortcuts(&bar), expected.map(shortcut));
    }

    #[test]
    fn the_keys_of_the_system_are_left_to_it() {
        let bar = [menu(vec![
            system(SystemItem::HideApplication),
            system(SystemItem::Services),
        ])];
        assert!(shortcuts(&bar).is_empty());
    }

    #[test]
    fn a_press_is_understood_like_the_keys_that_reach_the_window() {
        let copy = press(PhysicalKey::Code(KeyCode::KeyC), Some('c'), COMMAND).unwrap();
        assert!(copy.may_mean(shortcut("Cmd+C")));
        // On a Russian layout.
        let copy = press(PhysicalKey::Code(KeyCode::KeyC), Some('с'), COMMAND).unwrap();
        assert!(copy.may_mean(shortcut("Cmd+C")));
        assert!(!copy.may_mean(shortcut("Cmd+V")));
        // What AppKit says that Tab types depends on Shift.
        let control = Modifiers {
            control: true,
            shift: true,
            ..Modifiers::default()
        };
        let back = press(PhysicalKey::Code(KeyCode::Tab), Some('\u{19}'), control).unwrap();
        assert!(back.may_mean(shortcut("Ctrl+Shift+Tab")));
    }

    #[test]
    fn keys_that_type_nothing_are_known_by_their_place() {
        // AppKit gives the arrows private characters.
        let next = press(
            PhysicalKey::Code(KeyCode::ArrowRight),
            Some('\u{f703}'),
            COMMAND,
        );
        assert_eq!(next.map(|press| press.key), Some(Key::Right));
        let full = press(PhysicalKey::Code(KeyCode::F11), None, Modifiers::default());
        assert!(full.unwrap().may_mean(shortcut("F11")));
    }

    #[test]
    fn a_modifier_alone_is_not_a_press() {
        let command = PhysicalKey::Code(KeyCode::SuperLeft);
        assert_eq!(press(command, None, COMMAND), None);
    }
}
