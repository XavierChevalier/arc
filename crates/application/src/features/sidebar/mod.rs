//! The sidebar itself: shown or hidden, its width, rows being renamed, rows selected together.

use crate::core::Context;
use solstice_domain::ids::{ItemId, SpaceId};
use std::collections::BTreeSet;

#[derive(Clone, Debug, PartialEq)]
pub enum SidebarCommand {
    Toggle,
    SetWidth(f32),
    /// Shows a hidden sidebar while the pointer is at the edge.
    Peek(bool),
    StartRenaming(Renaming),
    StopRenaming,
    ToggleSelected(ItemId),
    /// Selects everything between the last selected row and this one.
    SelectTo(ItemId),
    ClearSelection,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Renaming {
    Item(ItemId),
    Space(SpaceId),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Sidebar {
    /// Takes its own room next to the page. Otherwise it hides, and floats while `peeking`.
    pub docked: bool,
    pub peeking: bool,
    pub width: f32,
    pub renaming: Option<Renaming>,
    pub selection: BTreeSet<ItemId>,
    pub(crate) selection_anchor: Option<ItemId>,
    /// Pixels travelled by a swipe between spaces, while the fingers are down.
    pub swipe: Option<f32>,
}

impl Default for Sidebar {
    fn default() -> Self {
        Self {
            docked: true,
            peeking: false,
            width: solstice_domain::layout::SIDEBAR_WIDTH,
            renaming: None,
            selection: BTreeSet::new(),
            selection_anchor: None,
            swipe: None,
        }
    }
}

pub(crate) fn handle(ctx: &mut Context<'_>, command: SidebarCommand) {
    let _ = (ctx, command);
}
