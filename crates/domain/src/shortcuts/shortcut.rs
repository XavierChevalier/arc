//! A key pressed together with modifiers, such as `CmdOrCtrl+Shift+T`.

use super::{Key, Platform};
use thiserror::Error;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "each modifier is held or not"
)]
pub struct Modifiers {
    pub control: bool,
    pub alt: bool,
    pub shift: bool,
    /// Command on macOS, Super elsewhere.
    pub meta: bool,
}

impl Modifiers {
    /// The modifier of most shortcuts: Command on macOS, Control elsewhere.
    pub fn primary(platform: Platform) -> Self {
        Self {
            control: platform == Platform::Linux,
            meta: platform == Platform::MacOs,
            ..Self::default()
        }
    }

    #[must_use]
    pub fn and(self, other: Self) -> Self {
        Self {
            control: self.control || other.control,
            alt: self.alt || other.alt,
            shift: self.shift || other.shift,
            meta: self.meta || other.meta,
        }
    }

    fn parse(name: &str, platform: Platform) -> Option<Self> {
        let none = Self::default();
        Some(match name.to_ascii_lowercase().as_str() {
            "cmdorctrl" | "commandorcontrol" => Self::primary(platform),
            "ctrl" | "control" => Self {
                control: true,
                ..none
            },
            "alt" | "option" => Self { alt: true, ..none },
            "shift" => Self {
                shift: true,
                ..none
            },
            "cmd" | "command" | "super" | "meta" => Self { meta: true, ..none },
            _ => return None,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Shortcut {
    pub modifiers: Modifiers,
    pub key: Key,
}

#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum ShortcutError {
    #[error("no key")]
    MissingKey,
    #[error("unknown key: {0}")]
    UnknownKey(String),
    #[error("more than one key")]
    SeveralKeys,
}

impl Shortcut {
    /// Reads the form used in the settings: modifiers and one key, joined by `+`.
    pub fn parse(text: &str, platform: Platform) -> Result<Self, ShortcutError> {
        let mut modifiers = Modifiers::default();
        let mut key = None;
        for name in text.split('+').map(str::trim) {
            if let Some(modifier) = Modifiers::parse(name, platform) {
                modifiers = modifiers.and(modifier);
            } else if name.is_empty() {
                return Err(ShortcutError::MissingKey);
            } else if key.is_some() {
                return Err(ShortcutError::SeveralKeys);
            } else {
                let parsed = Key::parse(name);
                key = Some(parsed.ok_or_else(|| ShortcutError::UnknownKey(name.into()))?);
            }
        }
        key.map(|key| Self { modifiers, key })
            .ok_or(ShortcutError::MissingKey)
    }

    /// Reads alternatives separated by spaces: `CmdOrCtrl+R F5`.
    pub fn parse_all(text: &str, platform: Platform) -> Result<Vec<Self>, ShortcutError> {
        text.split_whitespace()
            .map(|one| Self::parse(one, platform))
            .collect()
    }

    /// The form to write in the settings; [`Self::parse`] reads it back.
    pub fn to_setting(self, platform: Platform) -> String {
        let Modifiers {
            control,
            alt,
            shift,
            meta,
        } = self.modifiers;
        let (primary, other, other_name) = match platform {
            Platform::MacOs => (meta, control, "Ctrl"),
            Platform::Linux => (control, meta, "Super"),
        };
        let key = self.key.name();
        [
            primary.then_some("CmdOrCtrl"),
            other.then_some(other_name),
            alt.then_some("Alt"),
            shift.then_some("Shift"),
            Some(&key),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join("+")
    }

    /// One text per key to press, in the order of the platform, to draw them apart.
    pub fn keycaps(self, platform: Platform) -> Vec<String> {
        let held = self.modifiers;
        let modifiers = match platform {
            Platform::MacOs => [
                (held.control, "⌃"),
                (held.alt, "⌥"),
                (held.shift, "⇧"),
                (held.meta, "⌘"),
            ],
            Platform::Linux => [
                (held.meta, "Super"),
                (held.control, "Ctrl"),
                (held.alt, "Alt"),
                (held.shift, "Shift"),
            ],
        };
        modifiers
            .into_iter()
            .filter(|(held, _)| *held)
            .map(|(_, name)| name.to_owned())
            .chain([self.key.label(platform).into_owned()])
            .collect()
    }

    /// `⇧⌘T` on macOS, `Ctrl+Shift+T` elsewhere.
    pub fn label(self, platform: Platform) -> String {
        let separator = match platform {
            Platform::MacOs => "",
            Platform::Linux => "+",
        };
        self.keycaps(platform).join(separator)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Platform::{Linux, MacOs};
    use proptest::prelude::*;

    fn label(text: &str, platform: Platform) -> String {
        Shortcut::parse(text, platform).unwrap().label(platform)
    }

    #[test]
    fn a_shortcut_is_shown_with_symbols_on_macos_and_words_on_linux() {
        for (text, macos, linux) in [
            ("CmdOrCtrl+Shift+T", "⇧⌘T", "Ctrl+Shift+T"),
            ("ctrl+alt+super+shift+a", "⌃⌥⇧⌘A", "Super+Ctrl+Alt+Shift+A"),
            ("CmdOrCtrl+Plus", "⌘+", "Ctrl+Plus"),
            ("Alt+PageUp", "⌥⇞", "Alt+Page Up"),
            ("F12", "F12", "F12"),
            ("CmdOrCtrl+,", "⌘,", "Ctrl+,"),
        ] {
            assert_eq!(label(text, MacOs), macos);
            assert_eq!(label(text, Linux), linux);
        }
    }

    #[test]
    fn a_malformed_shortcut_says_why() {
        for (text, error) in [
            ("", ShortcutError::MissingKey),
            ("Ctrl+", ShortcutError::MissingKey),
            ("Ctrl+Shift", ShortcutError::MissingKey),
            ("Ctrl+A+B", ShortcutError::SeveralKeys),
            ("Hyper+A", ShortcutError::UnknownKey("Hyper".into())),
        ] {
            assert_eq!(Shortcut::parse(text, Linux), Err(error), "{text}");
        }
    }

    #[test]
    fn alternatives_are_separated_by_spaces() {
        let both = Shortcut::parse_all("CmdOrCtrl+R  F5", Linux).unwrap();
        assert_eq!(both.len(), 2);
        assert_eq!(both[1].key, Key::Function(5));
        assert_eq!(Shortcut::parse_all(" ", Linux), Ok(Vec::new()));
        assert!(Shortcut::parse_all("F5 Ctrl+", Linux).is_err());
    }

    fn any_key() -> impl Strategy<Value = Key> {
        prop_oneof![
            any::<char>().prop_filter_map("not a key", Key::typing),
            (1_u8..=24).prop_map(Key::Function),
            Just(Key::Tab),
            Just(Key::PageDown),
            Just(Key::Char('+')),
        ]
    }

    proptest! {
        #[test]
        fn a_shortcut_survives_the_settings(
            key in any_key(),
            (control, alt, shift, meta) in any::<(bool, bool, bool, bool)>(),
            macos in any::<bool>(),
        ) {
            let platform = if macos { MacOs } else { Linux };
            let modifiers = Modifiers { control, alt, shift, meta };
            let shortcut = Shortcut { modifiers, key };
            let written = shortcut.to_setting(platform);
            prop_assert_eq!(Shortcut::parse(&written, platform), Ok(shortcut));
            prop_assert_eq!(Shortcut::parse_all(&written, platform), Ok(vec![shortcut]));
        }
    }
}
