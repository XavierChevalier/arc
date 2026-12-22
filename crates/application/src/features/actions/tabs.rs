//! Tabs: the rows of the sidebar.

use super::situation::Situation;
use crate::command::Command;
use crate::features::command_bar::CommandBarCommand;
use crate::features::preview::PreviewCommand;
use crate::features::settings::SettingsCommand;
use crate::features::sidebar::{Renaming, SidebarCommand};
use crate::features::switcher::{self, SwitcherCommand};
use crate::features::tabs::{self, TabCommand};
use crate::features::windows::WindowCommand;
use solstice_domain::ids::ItemId;
use solstice_domain::omnibox::CommandBarMode;
use solstice_domain::settings::Settings;
use solstice_domain::shortcuts::ids;
use solstice_domain::workspace::{ArchiveReason, Section};

pub(super) fn command(here: &Situation<'_>, id: &str) -> Option<Command> {
    on_address(here, id).or_else(|| match id {
        ids::CLOSE_TAB => close(here),
        _ if here.has_sidebar() => on_row(here, id).or_else(|| around(here, id)),
        _ => None,
    })
}

/// About the address looked at, wherever it is shown.
fn on_address(here: &Situation<'_>, id: &str) -> Option<Command> {
    let tab = here.seen.filter(|_| here.address().is_some())?;
    Some(match id {
        ids::COPY_ADDRESS => TabCommand::CopyAddress(tab).into(),
        ids::COPY_ADDRESS_AS_MARKDOWN => TabCommand::CopyMarkdown(tab).into(),
        ids::COPY_CLEAN_ADDRESS => TabCommand::CopyCleanAddress(tab).into(),
        _ => return None,
    })
}

/// Closes what is in front: the preview, the mini window, the selected rows, else the tab.
fn close(here: &Situation<'_>) -> Option<Command> {
    if here.window.preview.is_some() {
        return Some(PreviewCommand::Close.into());
    }
    if !here.has_sidebar() {
        return Some(WindowCommand::Close.into());
    }
    if !here.window.sidebar.selection.is_empty() {
        return Some(TabCommand::CloseSelection.into());
    }
    let row = here.state.active_item(here.window)?;
    Some(TabCommand::Close(row).into())
}

/// About the row on screen.
fn on_row(here: &Situation<'_>, id: &str) -> Option<Command> {
    let (tab, row) = (here.tab?, here.state.active_item(here.window)?);
    let section = here.workspace.locate(row)?.section;
    Some(match id {
        ids::TOGGLE_PIN => TabCommand::TogglePin(row).into(),
        ids::TOGGLE_FAVORITE => TabCommand::ToggleFavorite(tab).into(),
        ids::DUPLICATE_TAB => TabCommand::Duplicate(row).into(),
        // Favourites are tiles: there is no name to type over.
        ids::RENAME_TAB if section != Section::Favorites => {
            SidebarCommand::StartRenaming(Renaming::Item(row)).into()
        }
        ids::RETURN_HOME => {
            let home = here.workspace.tab(tab)?.home_url.as_deref()?;
            let is_away = here.state.address(tab) != Some(home);
            return is_away.then(|| TabCommand::ReturnHome(tab).into());
        }
        ids::MOVE_TAB_UP => moved(here, row, false)?,
        ids::MOVE_TAB_DOWN => moved(here, row, true)?,
        _ => return None,
    })
}

fn moved(here: &Situation<'_>, item: ItemId, down: bool) -> Option<Command> {
    tabs::next_place(here.workspace, item, down)?;
    Some(TabCommand::Step { item, down }.into())
}

/// About the other rows, even when nothing is on screen.
fn around(here: &Situation<'_>, id: &str) -> Option<Command> {
    let (workspace, space, tab) = (here.workspace, here.window.space, here.tab);
    let shown = here.state.active_item(here.window);
    let activate = |item: Option<ItemId>| {
        let other = item.filter(|item| Some(*item) != shown)?;
        Some(TabCommand::Activate(other).into())
    };
    if let Some(index) = ids::GO_TO_TAB.iter().position(|numbered| *numbered == id) {
        return activate(workspace.nth_tab(space, index, tab));
    }
    match id {
        ids::NEW_TAB => Some(CommandBarCommand::Open(CommandBarMode::NewTab).into()),
        ids::REOPEN_TAB => {
            let mut archive = workspace.archive().iter();
            let was_closed = archive.any(|entry| entry.reason != ArchiveReason::Expired);
            was_closed.then(|| TabCommand::ReopenClosed.into())
        }
        ids::NEXT_TAB => activate(workspace.next_tab(space, tab)),
        ids::PREVIOUS_TAB => activate(workspace.previous_tab(space, tab)),
        ids::SWITCH_TAB => has_several_tabs(here).then(|| SwitcherCommand::Next.into()),
        ids::SWITCH_TAB_BACK => has_several_tabs(here).then(|| SwitcherCommand::Previous.into()),
        ids::CLEAR_TODAY => {
            let mut today = workspace.space(space)?.today.iter();
            let has_others = today.any(|row| Some(*row) != shown);
            has_others.then(|| TabCommand::ClearToday.into())
        }
        ids::TIDY_TITLES => tidy_titles(&here.state.settings),
        _ => None,
    }
}

fn has_several_tabs(here: &Situation<'_>) -> bool {
    switcher::can_open(here.state, here.window)
}

/// Titles are tidied for good, or not at all: once they are, there is nothing left to do.
fn tidy_titles(settings: &Settings) -> Option<Command> {
    let tidied = Settings {
        tidy_tab_titles: true,
        ..settings.clone()
    };
    (*settings != tidied).then(|| SettingsCommand::Replace(Box::new(tidied)).into())
}
