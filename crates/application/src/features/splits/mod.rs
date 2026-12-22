//! Tabs side by side.

use crate::core::Context;
use solstice_domain::ids::{ItemId, SplitId, TabId};
use solstice_domain::workspace::SplitSide;

#[derive(Clone, Debug, PartialEq)]
pub enum SplitCommand {
    /// Shows `tab` next to `target`, which may already be a split. A favourite is duplicated in
    /// the current space first.
    With {
        target: ItemId,
        tab: TabId,
        side: SplitSide,
    },
    /// The pane becomes a tab of its own, just after the split.
    Detach(TabId),
    Separate(SplitId),
    /// `position` goes from 0 to 1 along the axis.
    ResizeDivider {
        split: SplitId,
        divider: usize,
        position: f32,
    },
    ToggleAxis(SplitId),
    FocusPane(TabId),
    MovePane {
        tab: TabId,
        index: usize,
    },
}

pub(crate) fn handle(ctx: &mut Context<'_>, command: SplitCommand) {
    let _ = (ctx, command);
}
