//! User-facing actions and the keys bound to them.
//!
//! The catalogue is the single source for menus, shortcuts and the command bar: an action added
//! there is available everywhere.

mod action;
mod catalogue;
mod key;
mod keymap;
mod reserved;
mod shortcut;

pub use action::{ActionDefinition, Category};
pub use catalogue::{action, catalogue, ids};
pub use key::Key;
pub use keymap::{Conflict, KeyPress, Keymap, Problem};
pub use reserved::{Reservation, reservation};
pub use shortcut::{Modifiers, Shortcut, ShortcutError};

/// Conventions for keys differ between systems.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Platform {
    MacOs,
    Linux,
}
