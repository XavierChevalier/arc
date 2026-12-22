//! Spaces and folders. A mini window has none, and a private window only has its own.

use super::situation::Situation;
use crate::command::Command;
use crate::features::folders::FolderCommand;
use crate::features::spaces::SpaceCommand;
use solstice_domain::shortcuts::ids;

pub(super) fn command(here: &Situation<'_>, id: &str) -> Option<Command> {
    if id == ids::NEW_FOLDER && here.has_sidebar() {
        return Some(new_folder(here));
    }
    if !here.has_spaces() {
        return None;
    }
    let (spaces, current) = (here.workspace.spaces(), here.window.space);
    if let Some(index) = ids::GO_TO_SPACE.iter().position(|it| *it == id) {
        let space = spaces.get(index).filter(|space| space.id != current)?;
        return Some(SpaceCommand::Switch(space.id).into());
    }
    match id {
        ids::NEW_SPACE => Some(SpaceCommand::StartCreating.into()),
        ids::EDIT_SPACE => Some(SpaceCommand::StartEditing(current).into()),
        ids::DELETE_SPACE => (spaces.len() > 1).then(|| SpaceCommand::Delete(current).into()),
        ids::NEXT_SPACE => {
            let is_last = spaces.last().is_none_or(|space| space.id == current);
            (!is_last).then(|| SpaceCommand::Next.into())
        }
        ids::PREVIOUS_SPACE => {
            let is_first = spaces.first().is_none_or(|space| space.id == current);
            (!is_first).then(|| SpaceCommand::Previous.into())
        }
        ids::NEW_LIVE_FOLDER => Some(FolderCommand::EditFeed(None).into()),
        _ => None,
    }
}

/// Around the selected rows when there are some.
fn new_folder(here: &Situation<'_>) -> Command {
    let selection = &here.window.sidebar.selection;
    if selection.is_empty() {
        let space = here.window.space;
        return FolderCommand::Create { space }.into();
    }
    FolderCommand::Wrap(selection.iter().copied().collect()).into()
}
