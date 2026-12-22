//! Keys that cannot be given to an action: something else already needs them.

use super::{Key, Modifiers, Platform, Shortcut};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Reservation {
    /// The key types text or moves the cursor.
    Typing,
    /// Copy, paste, undo and their like.
    Editing,
    /// The desktop would catch it first.
    System,
}

const EDITING: &str = "CmdOrCtrl+A CmdOrCtrl+C CmdOrCtrl+V CmdOrCtrl+X CmdOrCtrl+Z \
CmdOrCtrl+Shift+Z CmdOrCtrl+Left CmdOrCtrl+Right CmdOrCtrl+Up CmdOrCtrl+Down \
CmdOrCtrl+Shift+Left CmdOrCtrl+Shift+Right CmdOrCtrl+Backspace";
const EDITING_MACOS: &str = "Alt+Left Alt+Right Alt+Shift+Left Alt+Shift+Right Alt+Backspace";
const EDITING_LINUX: &str = "Ctrl+Y Ctrl+Home Ctrl+End Ctrl+Delete";

const SYSTEM_MACOS: &str = "Cmd+H Cmd+Alt+H Cmd+Tab Cmd+Shift+Tab Cmd+Space Cmd+Alt+Escape \
Cmd+Ctrl+Q Cmd+Shift+Q Cmd+Shift+3 Cmd+Shift+4 Cmd+Shift+5 Cmd+` Ctrl+Up Ctrl+Down Ctrl+Left \
Ctrl+Right";
const SYSTEM_LINUX: &str = "Alt+Tab Alt+Shift+Tab Alt+F4 Ctrl+Alt+Delete Super+L Super+Tab";

/// Why a shortcut cannot be chosen, if it cannot.
pub fn reservation(shortcut: Shortcut, platform: Platform) -> Option<Reservation> {
    let (editing, system) = match platform {
        Platform::MacOs => (EDITING_MACOS, SYSTEM_MACOS),
        Platform::Linux => (EDITING_LINUX, SYSTEM_LINUX),
    };
    let listed = |list: &str| {
        list.split_whitespace()
            .any(|text| Shortcut::parse(text, platform) == Ok(shortcut))
    };
    if types_text(shortcut, platform) {
        Some(Reservation::Typing)
    } else if listed(EDITING) || listed(editing) {
        Some(Reservation::Editing)
    } else if listed(system) {
        Some(Reservation::System)
    } else {
        None
    }
}

fn types_text(shortcut: Shortcut, platform: Platform) -> bool {
    let Modifiers {
        control, alt, meta, ..
    } = shortcut.modifiers;
    match shortcut.key {
        Key::Function(_) => false,
        // Option types accents and symbols on macOS.
        Key::Char(_) if platform == Platform::MacOs => !(control || meta),
        _ => !(control || alt || meta),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Platform::{Linux, MacOs};

    fn reserved(text: &str, platform: Platform) -> Option<Reservation> {
        reservation(Shortcut::parse(text, platform).unwrap(), platform)
    }

    #[test]
    fn a_key_alone_keeps_typing() {
        for text in ["A", "Shift+A", "Enter", "Tab", "Shift+Left", "Escape"] {
            assert_eq!(reserved(text, Linux), Some(Reservation::Typing), "{text}");
            assert_eq!(reserved(text, MacOs), Some(Reservation::Typing), "{text}");
        }
        assert_eq!(reserved("F5", Linux), None);
    }

    #[test]
    fn option_types_symbols_on_macos_only() {
        assert_eq!(reserved("Alt+E", MacOs), Some(Reservation::Typing));
        assert_eq!(reserved("Alt+E", Linux), None);
    }

    #[test]
    fn editing_and_the_desktop_come_first() {
        assert_eq!(reserved("CmdOrCtrl+C", MacOs), Some(Reservation::Editing));
        assert_eq!(reserved("CmdOrCtrl+C", Linux), Some(Reservation::Editing));
        assert_eq!(reserved("Ctrl+C", MacOs), None);
        assert_eq!(reserved("Cmd+Tab", MacOs), Some(Reservation::System));
        assert_eq!(reserved("Alt+F4", Linux), Some(Reservation::System));
    }

    #[test]
    fn every_reserved_shortcut_is_well_formed() {
        for (list, platform) in [
            (EDITING, MacOs),
            (EDITING, Linux),
            (EDITING_MACOS, MacOs),
            (EDITING_LINUX, Linux),
            (SYSTEM_MACOS, MacOs),
            (SYSTEM_LINUX, Linux),
        ] {
            Shortcut::parse_all(list, platform).unwrap();
        }
    }
}
