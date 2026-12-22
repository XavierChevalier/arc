//! A key of the keyboard, without its modifiers.

use super::Platform;
use std::borrow::Cow;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Key {
    /// A key that types a character; letters in upper case. Build it with [`Key::typing`].
    Char(char),
    /// F1 to F24.
    Function(u8),
    Backspace,
    Delete,
    Down,
    End,
    Enter,
    Escape,
    Home,
    Left,
    PageDown,
    PageUp,
    Right,
    Space,
    Tab,
    Up,
}

/// Name in the settings, words shown on Linux, symbol shown on macOS.
const NAMED: &[(Key, &str, &str, &str)] = &[
    (Key::Backspace, "Backspace", "Backspace", "⌫"),
    (Key::Delete, "Delete", "Delete", "⌦"),
    (Key::Down, "Down", "Down", "↓"),
    (Key::End, "End", "End", "↘"),
    (Key::Enter, "Enter", "Enter", "↩"),
    (Key::Escape, "Escape", "Esc", "⎋"),
    (Key::Home, "Home", "Home", "↖"),
    (Key::Left, "Left", "Left", "←"),
    (Key::PageDown, "PageDown", "Page Down", "⇟"),
    (Key::PageUp, "PageUp", "Page Up", "⇞"),
    (Key::Right, "Right", "Right", "→"),
    (Key::Space, "Space", "Space", "Space"),
    (Key::Tab, "Tab", "Tab", "⇥"),
    (Key::Up, "Up", "Up", "↑"),
    // Written out: "Ctrl++" and "Ctrl+-" are hard to read, and `+` separates keys.
    (Key::Char('+'), "Plus", "Plus", "+"),
    (Key::Char('-'), "Minus", "Minus", "-"),
];

const ALIASES: &[(&str, Key)] = &[
    ("ArrowDown", Key::Down),
    ("ArrowLeft", Key::Left),
    ("ArrowRight", Key::Right),
    ("ArrowUp", Key::Up),
    ("Del", Key::Delete),
    ("Esc", Key::Escape),
    ("Return", Key::Enter),
];

impl Key {
    /// The key that types `c`. `None` for control characters.
    pub fn typing(c: char) -> Option<Self> {
        if c == ' ' || c == '\u{a0}' {
            return Some(Self::Space);
        }
        if c.is_control() || c.is_whitespace() {
            return None;
        }
        // `ß` has no single upper-case letter: it stays as it is.
        let mut upper = c.to_uppercase();
        match (upper.next(), upper.next()) {
            (Some(upper), None) => Some(Self::Char(upper)),
            _ => Some(Self::Char(c)),
        }
    }

    pub(super) fn parse(name: &str) -> Option<Self> {
        let named = NAMED.iter().map(|(key, name, _, _)| (*name, *key));
        if let Some((_, key)) = named
            .chain(ALIASES.iter().copied())
            .find(|(known, _)| known.eq_ignore_ascii_case(name))
        {
            return Some(key);
        }
        let mut chars = name.chars();
        match (chars.next(), chars.as_str()) {
            (Some(c), "") => Self::typing(c),
            (Some('f' | 'F'), number) => number
                .parse()
                .ok()
                .filter(|number| (1..=24).contains(number))
                .map(Self::Function),
            _ => None,
        }
    }

    /// The name that [`Key::parse`] understands.
    pub(super) fn name(self) -> Cow<'static, str> {
        self.written(|(_, name, _, _)| name)
    }

    pub(super) fn label(self, platform: Platform) -> Cow<'static, str> {
        self.written(|(_, _, words, symbol)| match platform {
            Platform::MacOs => symbol,
            Platform::Linux => words,
        })
    }

    fn written(
        self,
        column: impl Fn((Self, &'static str, &'static str, &'static str)) -> &'static str,
    ) -> Cow<'static, str> {
        if let Some(entry) = NAMED.iter().find(|(key, ..)| *key == self) {
            return Cow::Borrowed(column(*entry));
        }
        match self {
            Self::Char(c) => Cow::Owned(c.to_string()),
            Self::Function(number) => Cow::Owned(format!("F{number}")),
            // Every other key is in the table; a test guards it.
            other => Cow::Owned(format!("{other:?}")),
        }
    }

    pub(super) fn is_latin_letter(self) -> bool {
        matches!(self, Self::Char(c) if c.is_ascii_alphabetic())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_named_key_reads_back_from_its_name() {
        for (key, name, ..) in NAMED {
            assert_eq!(Key::parse(name), Some(*key));
            assert_eq!(key.name(), *name);
        }
    }

    #[test]
    fn letters_are_the_same_key_in_both_cases() {
        assert_eq!(Key::typing('t'), Some(Key::Char('T')));
        assert_eq!(Key::typing('é'), Some(Key::Char('É')));
        assert_eq!(Key::typing('ß'), Some(Key::Char('ß')));
        assert_eq!(Key::typing(' '), Some(Key::Space));
        assert_eq!(Key::typing('\t'), None);
    }

    #[test]
    fn names_are_read_in_any_case_and_unknown_ones_refused() {
        assert_eq!(Key::parse("escape"), Some(Key::Escape));
        assert_eq!(Key::parse("RETURN"), Some(Key::Enter));
        assert_eq!(Key::parse("f12"), Some(Key::Function(12)));
        assert_eq!(Key::parse("F"), Some(Key::Char('F')));
        for unknown in ["", "F0", "F25", "Fx", "Hyper", "ab"] {
            assert_eq!(Key::parse(unknown), None, "{unknown}");
        }
    }
}
