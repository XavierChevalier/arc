//! Going through recent tabs while a key is held.

use crate::core::Context;
use solstice_domain::ids::TabId;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SwitcherCommand {
    /// Opens the switcher on the previous tab, then moves.
    Next,
    Previous,
    Choose(TabId),
    /// The key was released.
    Commit,
    Cancel,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Switcher {
    /// Most recently used first; the first one is on screen.
    pub tabs: Vec<TabId>,
    pub selected: usize,
}

pub(crate) fn handle(ctx: &mut Context<'_>, command: SwitcherCommand) {
    let _ = (ctx, command);
}
