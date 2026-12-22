//! Spaces, and the places where there is nothing.

use super::{Menu, grouped};
use crate::sidebar::kit::Kit;
use solstice_application::features::folders::FolderCommand;
use solstice_application::features::sidebar::{Renaming, SidebarCommand};
use solstice_application::features::spaces::SpaceCommand;
use solstice_application::features::tabs::TabCommand;
use solstice_domain::ids::SpaceId;
use solstice_domain::omnibox::CommandBarMode;
use solstice_domain::shortcuts::ids;
use solstice_ui::controls::MenuItem;

/// Every action of a menu about spaces comes from the catalogue: they all have a name there.
pub(in crate::sidebar) fn of_space(kit: &Kit, space: SpaceId) -> Menu {
    Menu::new(kit, move |kit| {
        let words = kit.words;
        let rename = SidebarCommand::StartRenaming(Renaming::Space(space)).into();
        // The last space cannot go: there would be nowhere to browse.
        let alone = kit.spaces.len() < 2;
        grouped([
            vec![
                kit.action(ids::EDIT_SPACE, SpaceCommand::StartEditing(space))
                    .icon("palette"),
                MenuItem::new(words.row_rename(), rename).icon("edit"),
            ],
            vec![
                kit.action(ids::NEW_FOLDER, FolderCommand::Create { space })
                    .icon("folder-plus"),
                kit.action(ids::NEW_LIVE_FOLDER, FolderCommand::EditFeed(None))
                    .icon("rss"),
            ],
            vec![
                kit.action(ids::NEW_SPACE, SpaceCommand::StartCreating)
                    .icon("plus"),
                kit.action(ids::DELETE_SPACE, SpaceCommand::Delete(space))
                    .icon("trash")
                    .danger()
                    .disabled(alone),
            ],
        ])
    })
}

pub(in crate::sidebar) fn of_empty_area(kit: &Kit) -> Menu {
    Menu::new(kit, |kit| {
        let words = kit.words;
        let space = kit.space;
        let new_tab =
            solstice_application::features::command_bar::CommandBarCommand::Open(
                CommandBarMode::NewTab,
            );
        grouped([
            vec![
                kit.action(ids::NEW_TAB, new_tab).icon("plus"),
                kit.action(ids::REOPEN_TAB, TabCommand::ReopenClosed)
                    .icon("history"),
            ],
            vec![
                kit.action(ids::NEW_FOLDER, FolderCommand::Create { space })
                    .icon("folder-plus"),
                kit.action(ids::NEW_LIVE_FOLDER, FolderCommand::EditFeed(None))
                    .icon("rss"),
            ],
            vec![
                MenuItem::new(words.sidebar_sort_by_site(), TabCommand::SortBySite.into())
                    .icon("sort"),
                kit.action(ids::CLEAR_TODAY, TabCommand::ClearToday)
                    .icon("sweep"),
            ],
            vec![
                kit.action(ids::EDIT_SPACE, SpaceCommand::StartEditing(space))
                    .icon("palette"),
            ],
        ])
    })
}
