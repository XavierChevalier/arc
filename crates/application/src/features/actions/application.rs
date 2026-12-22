//! Windows, the interface around the page, the library and the application itself.

use super::situation::Situation;
use crate::command::Command;
use crate::features::boards::BoardCommand;
use crate::features::command_bar::CommandBarCommand;
use crate::features::library::LibraryCommand;
use crate::features::notes::NoteCommand;
use crate::features::preview::PreviewCommand;
use crate::features::settings::SettingsCommand;
use crate::features::sidebar::SidebarCommand;
use crate::features::windows::WindowCommand;
use crate::internal_page::{LibrarySection, SettingsSection};
use crate::ports::system::DefaultBrowser;
use crate::state::WindowKind;
use solstice_domain::omnibox::CommandBarMode;
use solstice_domain::settings::Settings;
use solstice_domain::shortcuts::ids;

pub(super) fn command(here: &Situation<'_>, id: &str) -> Option<Command> {
    anywhere(here, id)
        .or_else(|| page_outside_spaces(here, id))
        .or_else(|| here.has_sidebar().then(|| in_a_tab(here, id)).flatten())
}

fn anywhere(here: &Situation<'_>, id: &str) -> Option<Command> {
    Some(match id {
        ids::EDIT_ADDRESS => {
            let mode = here
                .tab
                .map_or(CommandBarMode::NewTab, |_| CommandBarMode::EditAddress);
            CommandBarCommand::Open(mode).into()
        }
        ids::SHOW_ACTIONS => CommandBarCommand::Open(CommandBarMode::Actions).into(),
        ids::FULL_SCREEN => WindowCommand::ToggleFullscreen.into(),
        ids::NEW_WINDOW => WindowCommand::New.into(),
        ids::NEW_PRIVATE_WINDOW => WindowCommand::NewPrivate.into(),
        ids::NEW_MINI_WINDOW => WindowCommand::NewMini.into(),
        ids::MINIMIZE_WINDOW => WindowCommand::Minimize.into(),
        ids::CLOSE_WINDOW => WindowCommand::Close.into(),
        ids::QUIT => WindowCommand::Quit.into(),
        ids::SET_DEFAULT_BROWSER => {
            let is_ours = here.state.default_browser == DefaultBrowser::Yes;
            return (!is_ours).then(|| SettingsCommand::MakeDefaultBrowser.into());
        }
        _ => return None,
    })
}

/// Previews and mini windows: pages that are not tabs yet.
fn page_outside_spaces(here: &Situation<'_>, id: &str) -> Option<Command> {
    let window = here.window;
    let (command, makes_sense) = match id {
        ids::PROMOTE_PREVIEW => (PreviewCommand::Keep, window.preview.is_some()),
        ids::CLOSE_PREVIEW => (PreviewCommand::Close, window.preview.is_some()),
        ids::MOVE_TO_SPACE => {
            let has_page = window.kind == WindowKind::Mini && here.tab.is_some();
            (PreviewCommand::SendToSpace(window.space), has_page)
        }
        _ => return None,
    };
    makes_sense.then(|| command.into())
}

/// What needs a sidebar, or opens a page of the browser in a tab.
fn in_a_tab(here: &Situation<'_>, id: &str) -> Option<Command> {
    let library = |section| LibraryCommand::Open(section).into();
    let settings = |section| SettingsCommand::Open(section).into();
    Some(match id {
        ids::TOGGLE_SIDEBAR => SidebarCommand::Toggle.into(),
        ids::TOGGLE_TOOLBAR => {
            let current = &*here.state.settings;
            let toggled = Settings {
                show_toolbar: !current.show_toolbar,
                ..current.clone()
            };
            SettingsCommand::Replace(Box::new(toggled)).into()
        }
        ids::LIBRARY | ids::ARCHIVE => library(LibrarySection::Archive),
        ids::HISTORY if here.window.kind != WindowKind::Private => library(LibrarySection::History),
        ids::DOWNLOADS => library(LibrarySection::Downloads),
        ids::NEW_BOARD => BoardCommand::Create.into(),
        ids::NEW_NOTE => NoteCommand::Create.into(),
        ids::SETTINGS => settings(SettingsSection::General),
        ids::CLEAR_BROWSING_DATA => settings(SettingsSection::Privacy),
        ids::IMPORT_DATA => settings(SettingsSection::Import),
        _ => return None,
    })
}
