//! A page floating over the current tab, not yet a tab; and mini windows, which hold one page
//! outside any space.

use crate::core::Context;
use solstice_domain::ids::{SpaceId, TabId};
use solstice_domain::workspace::SplitSide;

#[derive(Clone, Debug, PartialEq)]
pub enum PreviewCommand {
    Open {
        url: String,
    },
    Close,
    /// The page becomes a tab, without loading again.
    Keep,
    /// The page becomes a pane next to the current tab.
    KeepInSplit(SplitSide),
    /// In a mini window: the page moves to a space of a main window, and the mini window closes.
    SendToSpace(SpaceId),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Preview {
    pub tab: TabId,
    /// The tab that was on screen.
    pub opener: Option<TabId>,
}

pub(crate) fn handle(ctx: &mut Context<'_>, command: PreviewCommand) {
    let _ = (ctx, command);
}
