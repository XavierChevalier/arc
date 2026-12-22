//! The names of keys, as they are printed on the keyboards of each language.

use super::Words;
use solstice_application::ports::vocabulary::Language;
use solstice_domain::shortcuts::{Platform, Shortcut};

/// In English, as shortcuts name them, and in French.
const FRENCH: &[(&str, &str)] = &[
    ("Shift", "Maj"),
    ("Enter", "Entrée"),
    ("Esc", "Échap"),
    ("Space", "Espace"),
    ("Backspace", "Retour arrière"),
    ("Delete", "Suppr"),
    ("Home", "Début"),
    ("End", "Fin"),
    ("Page Up", "Page préc."),
    ("Page Down", "Page suiv."),
    ("Left", "Gauche"),
    ("Right", "Droite"),
    ("Up", "Haut"),
    ("Down", "Bas"),
    ("Minus", "Moins"),
];

impl Words {
    /// The keys of a shortcut, one by one.
    pub fn keycaps(self, shortcut: Shortcut, platform: Platform) -> Vec<String> {
        let caps = shortcut.keycaps(platform).into_iter();
        caps.map(|cap| match self.language() {
            Language::English => cap,
            Language::French => {
                let translated = FRENCH.iter().find(|(english, _)| *english == cap);
                translated.map_or(cap, |(_, french)| (*french).to_owned())
            }
        })
        .collect()
    }

    /// `⇧⌘T` on macOS, `Ctrl+Maj+T` in French elsewhere.
    pub fn keys(self, shortcut: Shortcut, platform: Platform) -> String {
        let separator = match platform {
            Platform::MacOs => "",
            Platform::Linux => "+",
        };
        self.keycaps(shortcut, platform).join(separator)
    }
}
