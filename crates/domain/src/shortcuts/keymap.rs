//! From a pressed key to an action: the defaults, corrected by the user.

use super::{Key, Modifiers, Platform, Reservation, Shortcut, ShortcutError};
use super::{action, catalogue, reservation};
use std::collections::BTreeMap;
use thiserror::Error;

/// A key as the keyboard reports it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyPress {
    pub modifiers: Modifiers,
    /// What the key means on the layout of the user, modifiers included.
    pub key: Key,
    /// What a key at the same place means on a US layout, when known. It rescues shortcuts on
    /// layouts where digits need Shift, or that do not type Latin letters.
    pub base: Option<Key>,
}

impl KeyPress {
    /// Whether this press can trigger a shortcut, as read by [`Keymap::action_for`].
    pub fn may_mean(self, shortcut: Shortcut) -> bool {
        readings(self).any(|reading| reading == shortcut)
    }
}

/// Two actions want the same keys; only `kept` gets them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Conflict {
    pub shortcut: Shortcut,
    pub kept: &'static str,
    pub dropped: &'static str,
}

/// An entry of the settings that cannot be used. The action keeps its default.
#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum Problem {
    #[error("there is no action named {0}")]
    UnknownAction(String),
    #[error("{action}: {error}")]
    Malformed {
        action: &'static str,
        error: ShortcutError,
    },
    #[error("{action}: {shortcut:?} is reserved")]
    Reserved {
        action: &'static str,
        shortcut: Shortcut,
        reservation: Reservation,
    },
}

#[derive(Clone, Debug, Default)]
pub struct Keymap {
    actions: BTreeMap<Shortcut, &'static str>,
    shortcuts: BTreeMap<&'static str, Vec<Shortcut>>,
    conflicts: Vec<Conflict>,
    problems: Vec<Problem>,
}

impl Keymap {
    /// Applies `Settings::shortcut_overrides` to the defaults. What the user chose wins over a
    /// default; between two choices, the first action of the catalogue wins.
    pub fn new(platform: Platform, overrides: &BTreeMap<String, String>) -> Self {
        let mut keymap = Self::default();
        let mut chosen = BTreeMap::new();
        for (id, text) in overrides {
            match chosen_shortcuts(id, text, platform) {
                Ok((id, shortcuts)) => {
                    chosen.insert(id, shortcuts);
                }
                Err(problem) => keymap.problems.push(problem),
            }
        }
        for action in catalogue() {
            for shortcut in chosen.get(action.id).into_iter().flatten() {
                keymap.bind(*shortcut, action.id);
            }
        }
        for action in catalogue().filter(|action| !chosen.contains_key(action.id)) {
            for shortcut in action.default_shortcuts(platform) {
                keymap.bind(shortcut, action.id);
            }
        }
        keymap
    }

    fn bind(&mut self, shortcut: Shortcut, id: &'static str) {
        match self.actions.get(&shortcut) {
            Some(kept) if *kept == id => {}
            Some(kept) => self.conflicts.push(Conflict {
                shortcut,
                kept,
                dropped: id,
            }),
            None => {
                self.actions.insert(shortcut, id);
                self.shortcuts.entry(id).or_default().push(shortcut);
            }
        }
    }

    /// The action to run for a pressed key.
    pub fn action_for(&self, press: KeyPress) -> Option<&'static str> {
        readings(press).find_map(|shortcut| self.owner(shortcut))
    }

    /// The action bound to exactly this shortcut, to warn before it is given to another.
    pub fn owner(&self, shortcut: Shortcut) -> Option<&'static str> {
        self.actions.get(&shortcut).copied()
    }

    /// The shortcuts that trigger an action, the one to show first.
    pub fn shortcuts_of(&self, id: &str) -> &[Shortcut] {
        self.shortcuts.get(id).map_or(&[], Vec::as_slice)
    }

    pub fn conflicts(&self) -> &[Conflict] {
        &self.conflicts
    }

    pub fn problems(&self) -> &[Problem] {
        &self.problems
    }
}

fn chosen_shortcuts(
    id: &str,
    text: &str,
    platform: Platform,
) -> Result<(&'static str, Vec<Shortcut>), Problem> {
    let action = action(id)
        .ok_or_else(|| Problem::UnknownAction(id.into()))?
        .id;
    let shortcuts = Shortcut::parse_all(text, platform)
        .map_err(|error| Problem::Malformed { action, error })?;
    for shortcut in &shortcuts {
        if let Some(reservation) = reservation(*shortcut, platform) {
            return Err(Problem::Reserved {
                action,
                shortcut: *shortcut,
                reservation,
            });
        }
    }
    Ok((action, shortcuts))
}

/// The shortcuts a key press may stand for, the most literal first.
fn readings(press: KeyPress) -> impl Iterator<Item = Shortcut> {
    let KeyPress {
        modifiers,
        key,
        base,
    } = press;
    let without_shift = Modifiers {
        shift: false,
        ..modifiers
    };
    // Shift may only be there to reach the character: `+` on a US keyboard, digits on a French one.
    let shift_types = modifiers.shift && matches!(key, Key::Char(c) if !c.is_alphabetic());
    // `+` and `=` share a key on most layouts, and nobody holds Shift to zoom in.
    let is_unshifted_plus = key == Key::Char('=');
    // Letters mean what the layout says; a symbol or a non-Latin letter may hide the key meant.
    let physical = base.filter(|base| *base != key && !key.is_latin_letter());
    let shortcut = |modifiers, key| Shortcut { modifiers, key };
    [
        Some(shortcut(modifiers, key)),
        shift_types.then(|| shortcut(without_shift, key)),
        is_unshifted_plus.then(|| shortcut(without_shift, Key::Char('+'))),
        physical.map(|base| shortcut(modifiers, base)),
    ]
    .into_iter()
    .flatten()
}

#[cfg(test)]
#[path = "keymap_tests.rs"]
mod tests;
