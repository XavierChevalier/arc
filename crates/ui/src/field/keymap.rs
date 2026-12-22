//! What keys mean in a text field, on each system.

use super::editor::Step;
use crate::input::{Key, KeyInput, Modifiers, Platform};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Destination {
    Step(Step, bool),
    /// Towards the left or the right of the screen, by letters.
    Left,
    Right,
    /// The start or the end of the line as it is on screen.
    Line(bool),
    /// The line above or below.
    Row(bool),
    Page(bool),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Command {
    Move {
        to: Destination,
        extend: bool,
    },
    Erase(Destination),
    Insert(String),
    SelectAll,
    Copy,
    Cut,
    Paste,
    Undo,
    Redo,
    /// Enter, and whether a modifier insists on sending the text.
    Enter {
        insist: bool,
    },
}

/// The command for a key, if it is one of a text field.
pub(crate) fn command(input: &KeyInput, platform: Platform) -> Option<Command> {
    let modifiers = input.modifiers;
    if input.key == Key::Enter {
        let insist = modifiers.control || modifiers.meta;
        return (!modifiers.alt || platform == Platform::MacOs)
            .then_some(Command::Enter { insist });
    }
    let special = match platform {
        Platform::MacOs => mac_command(input),
        Platform::Linux => linux_command(input),
    };
    special.or_else(|| typed(input, platform).map(Command::Insert))
}

/// The text typed by a key. Option writes special letters on macOS; Alt opens menus elsewhere.
fn typed(input: &KeyInput, platform: Platform) -> Option<String> {
    let Modifiers {
        control, alt, meta, ..
    } = input.modifiers;
    if control || meta || (alt && platform != Platform::MacOs) {
        return None;
    }
    let text = input.text.as_ref()?;
    let printable = !text.is_empty() && !text.contains(char::is_control);
    printable.then(|| text.clone())
}

/// The shortcuts held with the main modifier: Command on macOS, Control elsewhere.
fn shortcut(letter: char, shift: bool) -> Option<Command> {
    Some(match (letter, shift) {
        ('a', false) => Command::SelectAll,
        ('c', false) => Command::Copy,
        ('x', false) => Command::Cut,
        // With Shift: without the formatting, which a field never keeps.
        ('v', _) => Command::Paste,
        ('z', false) => Command::Undo,
        ('z', true) => Command::Redo,
        _ => return None,
    })
}

fn mac_command(input: &KeyInput) -> Option<Command> {
    let Modifiers {
        shift,
        control,
        alt,
        meta,
    } = input.modifiers;
    let key = &input.key;
    let to = |to| Some(Command::Move { to, extend: shift });
    let back = |forward| match (alt, meta) {
        (_, true) => Destination::Line(forward),
        (true, false) => Destination::Step(Step::Word, forward),
        (false, false) => Destination::Step(Step::Grapheme, forward),
    };
    let letter = input.shortcut_character();
    if let Some(letter) = letter.filter(|_| meta && !control && !alt) {
        return shortcut(letter, shift);
    }
    if control && !meta && !alt {
        return mac_control(letter?, shift);
    }
    match key {
        Key::ArrowLeft if !meta && !alt => to(Destination::Left),
        Key::ArrowRight if !meta && !alt => to(Destination::Right),
        Key::ArrowLeft => to(back(false)),
        Key::ArrowRight => to(back(true)),
        Key::ArrowUp | Key::ArrowDown => {
            let forward = *key == Key::ArrowDown;
            to(match (alt, meta) {
                (_, true) => Destination::Step(Step::Document, forward),
                (true, false) => Destination::Step(Step::Paragraph, forward),
                (false, false) => Destination::Row(forward),
            })
        }
        Key::Home => to(Destination::Step(Step::Document, false)),
        Key::End => to(Destination::Step(Step::Document, true)),
        Key::PageUp => to(Destination::Page(false)),
        Key::PageDown => to(Destination::Page(true)),
        Key::Backspace => Some(Command::Erase(back(false))),
        Key::Delete => Some(Command::Erase(back(true))),
        _ => None,
    }
}

/// The old shortcuts that every text field of macOS still knows.
fn mac_control(letter: char, shift: bool) -> Option<Command> {
    let to = |to| Some(Command::Move { to, extend: shift });
    let grapheme = |forward| Destination::Step(Step::Grapheme, forward);
    let paragraph = |forward| Destination::Step(Step::Paragraph, forward);
    match letter {
        'a' => to(paragraph(false)),
        'e' => to(paragraph(true)),
        'b' => to(grapheme(false)),
        'f' => to(grapheme(true)),
        'p' => to(Destination::Row(false)),
        'n' => to(Destination::Row(true)),
        'h' => Some(Command::Erase(grapheme(false))),
        'd' => Some(Command::Erase(grapheme(true))),
        'k' => Some(Command::Erase(paragraph(true))),
        _ => None,
    }
}

fn linux_command(input: &KeyInput) -> Option<Command> {
    let Modifiers {
        shift,
        control,
        alt,
        meta,
    } = input.modifiers;
    let key = &input.key;
    if alt || meta {
        return None;
    }
    let to = |to| Some(Command::Move { to, extend: shift });
    let step = |forward| {
        let step = if control { Step::Word } else { Step::Grapheme };
        Destination::Step(step, forward)
    };
    match key {
        Key::Character(_) if control => match input.shortcut_character()? {
            'y' if !shift => Some(Command::Redo),
            letter => shortcut(letter, shift),
        },
        Key::Insert if shift && !control => Some(Command::Paste),
        Key::Insert if control && !shift => Some(Command::Copy),
        Key::Delete if shift && !control => Some(Command::Cut),
        Key::ArrowLeft if !control => to(Destination::Left),
        Key::ArrowRight if !control => to(Destination::Right),
        Key::ArrowLeft => to(step(false)),
        Key::ArrowRight => to(step(true)),
        Key::ArrowUp | Key::ArrowDown => {
            let forward = *key == Key::ArrowDown;
            to(if control {
                Destination::Step(Step::Paragraph, forward)
            } else {
                Destination::Row(forward)
            })
        }
        Key::Home if control => to(Destination::Step(Step::Document, false)),
        Key::End if control => to(Destination::Step(Step::Document, true)),
        Key::Home => to(Destination::Line(false)),
        Key::End => to(Destination::Line(true)),
        Key::PageUp if !control => to(Destination::Page(false)),
        Key::PageDown if !control => to(Destination::Page(true)),
        Key::Backspace => Some(Command::Erase(step(false))),
        Key::Delete => Some(Command::Erase(step(true))),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WORD_BACK: Destination = Destination::Step(Step::Word, false);

    fn on(platform: Platform, modifiers: Modifiers, key: impl Into<Key>) -> Option<Command> {
        command(&KeyInput::new((modifiers, key.into())), platform)
    }

    #[test]
    fn each_system_has_its_own_main_modifier() {
        let (mac, linux) = (Platform::MacOs, Platform::Linux);
        assert_eq!(on(mac, Modifiers::META, 'c'), Some(Command::Copy));
        assert_eq!(on(mac, Modifiers::CONTROL, 'c'), None);
        assert_eq!(on(linux, Modifiers::CONTROL, 'c'), Some(Command::Copy));
        assert_eq!(on(linux, Modifiers::META, 'c'), None);
    }

    #[test]
    fn words_are_erased_with_option_or_control() {
        let erased = Some(Command::Erase(WORD_BACK));
        assert_eq!(on(Platform::MacOs, Modifiers::ALT, Key::Backspace), erased);
        assert_eq!(
            on(Platform::Linux, Modifiers::CONTROL, Key::Backspace),
            erased
        );
    }

    #[test]
    fn option_types_special_letters_on_mac_only() {
        let mut input = KeyInput::new((Modifiers::ALT, Key::from('ø')));
        input.text = Some("ø".into());
        let typed = Some(Command::Insert("ø".into()));
        assert_eq!(command(&input, Platform::MacOs), typed);
        assert_eq!(command(&input, Platform::Linux), None);
    }

    #[test]
    fn shift_extends_the_selection() {
        let extended = Some(Command::Move {
            to: Destination::Line(false),
            extend: true,
        });
        assert_eq!(on(Platform::Linux, Modifiers::SHIFT, Key::Home), extended);
    }

    #[test]
    fn redo_has_two_shortcuts_on_linux() {
        let both = Modifiers {
            shift: true,
            ..Modifiers::CONTROL
        };
        assert_eq!(on(Platform::Linux, both, 'Z'), Some(Command::Redo));
        assert_eq!(
            on(Platform::Linux, Modifiers::CONTROL, 'y'),
            Some(Command::Redo)
        );
    }

    #[test]
    fn keys_that_type_nothing_are_left_to_others() {
        for key in [Key::Function(5), Key::Escape, Key::Tab, Key::Other] {
            assert_eq!(on(Platform::Linux, Modifiers::NONE, key), None);
        }
    }

    #[test]
    fn a_keyboard_without_latin_letters_has_the_same_shortcuts() {
        // The key of C on a Russian keyboard.
        let mut input = KeyInput::new((Modifiers::CONTROL, Key::from('с')));
        input.native.virtual_key = u16::from(b'C');
        assert_eq!(command(&input, Platform::Linux), Some(Command::Copy));
        // The letter written on the key goes first: this one types A on a French keyboard.
        let mut input = KeyInput::new((Modifiers::CONTROL, Key::from('a')));
        input.native.virtual_key = u16::from(b'Q');
        assert_eq!(command(&input, Platform::Linux), Some(Command::SelectAll));
    }
}
