//! Spaces, and the places where there is nothing.

use super::{Item, Menu, grouped};
use crate::sidebar::kit::Kit;
use solstice_application::Command;
use solstice_application::features::command_bar::CommandBarCommand;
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
            folders(kit, space),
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

/// New folders for a space. A live one starts in the space on screen, wherever the menu is.
fn folders(kit: &Kit, space: SpaceId) -> Vec<Item> {
    let here = space == kit.space;
    let ordinary = kit.available(ids::NEW_FOLDER, FolderCommand::Create { space });
    let live = kit
        .available(ids::NEW_LIVE_FOLDER, FolderCommand::EditFeed(None))
        .filter(|_| here);
    let ordinary = ordinary.map(|item| item.icon("folder-plus"));
    let live = live.map(|item| item.icon("rss"));
    ordinary.into_iter().chain(live).collect()
}

pub(in crate::sidebar) fn of_empty_area(kit: &Kit) -> Menu {
    Menu::new(kit, |kit| {
        let words = kit.words;
        let new_tab = CommandBarCommand::Open(CommandBarMode::NewTab);
        let entry = |id, icon, command: Command| Some(kit.available(id, command)?.icon(icon));
        let tabs = [
            entry(ids::NEW_TAB, "plus", new_tab.into()),
            entry(ids::REOPEN_TAB, "history", TabCommand::ReopenClosed.into()),
        ];
        let clear = entry(ids::CLEAR_TODAY, "sweep", TabCommand::ClearToday.into());
        // Whoever has nothing to clear has nothing to sort.
        let sort = clear.is_some().then(|| {
            MenuItem::new(words.sidebar_sort_by_site(), TabCommand::SortBySite.into()).icon("sort")
        });
        let edit = SpaceCommand::StartEditing(kit.space).into();
        grouped([
            tabs.into_iter().flatten().collect(),
            folders(kit, kit.space),
            sort.into_iter().chain(clear).collect(),
            entry(ids::EDIT_SPACE, "palette", edit)
                .into_iter()
                .collect(),
        ])
    })
}
