//! Tabs side by side.

use super::situation::Situation;
use crate::command::Command;
use crate::effect::KeyboardMove;
use crate::features::command_bar::CommandBarCommand;
use crate::features::splits::SplitCommand;
use crate::features::tabs::{self, TabCommand};
use crate::features::windows::WindowCommand;
use solstice_domain::ids::TabId;
use solstice_domain::omnibox::CommandBarMode;
use solstice_domain::shortcuts::ids;
use solstice_domain::workspace::{MAX_PANES, Split, SplitSide};

pub(super) fn command(here: &Situation<'_>, id: &str) -> Option<Command> {
    if !here.has_sidebar() {
        return None;
    }
    let step = |way| Some(WindowCommand::MoveKeyboard(way).into());
    match id {
        ids::FOCUS_NEXT_PANE => return step(KeyboardMove::Next),
        ids::FOCUS_PREVIOUS_PANE => return step(KeyboardMove::Previous),
        _ => {}
    }
    let tab = here.tab?;
    match id {
        ids::SPLIT_RIGHT => {
            has_room(here).then(|| CommandBarCommand::Open(CommandBarMode::AddSplit).into())
        }
        ids::SPLIT_BELOW => split_below(here),
        _ => in_split(here, here.state.active_split(here.window)?, tab, id),
    }
}

fn has_room(here: &Situation<'_>) -> bool {
    here.state.active_panes(here.window).len() < MAX_PANES
}

/// With the tab used before this one: the command bar always adds a pane on the right.
fn split_below(here: &Situation<'_>) -> Option<Command> {
    let tab = tabs::used_before(here.state, here.window).filter(|_| has_room(here))?;
    let split = SplitCommand::With {
        target: here.state.active_item(here.window)?,
        tab,
        side: SplitSide::Bottom,
    };
    Some(split.into())
}

fn in_split(here: &Situation<'_>, split: &Split, tab: TabId, id: &str) -> Option<Command> {
    Some(match id {
        ids::CLOSE_PANE => {
            let is_kept = here.workspace.locate(split.id)?.section.is_kept();
            // Closing a kept tab only unloads it: the pane would still be there.
            if is_kept {
                SplitCommand::Detach(tab).into()
            } else {
                TabCommand::Close(tab.into()).into()
            }
        }
        ids::SEPARATE_SPLIT => SplitCommand::Separate(split.id).into(),
        _ => return None,
    })
}
