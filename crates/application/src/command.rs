//! Everything the user can ask for. The interface only produces commands; it never changes state.

use crate::features::boards::BoardCommand;
use crate::features::browsing::PageCommand;
use crate::features::capture::CaptureCommand;
use crate::features::command_bar::CommandBarCommand;
use crate::features::downloads::DownloadCommand;
use crate::features::find::FindCommand;
use crate::features::folders::FolderCommand;
use crate::features::import::{ImportCommand, WelcomeCommand};
use crate::features::library::{HistoryCommand, LibraryCommand};
use crate::features::media::MiniPlayerCommand;
use crate::features::notes::NoteCommand;
use crate::features::passwords::PasswordCommand;
use crate::features::permissions::SiteCommand;
use crate::features::preview::PreviewCommand;
use crate::features::prompts::PromptCommand;
use crate::features::routing::RoutingCommand;
use crate::features::settings::SettingsCommand;
use crate::features::sidebar::SidebarCommand;
use crate::features::spaces::{ProfileCommand, SpaceCommand};
use crate::features::splits::SplitCommand;
use crate::features::switcher::SwitcherCommand;
use crate::features::tabs::TabCommand;
use crate::features::toasts::ToastCommand;
use crate::features::tweaks::TweakCommand;
use crate::features::windows::WindowCommand;
use solstice_domain::ids::TabId;

#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    /// An action by its name: see [`solstice_domain::shortcuts::ids`].
    Action(&'static str),
    Tab(TabCommand),
    Page(TabId, PageCommand),
    Space(SpaceCommand),
    Profile(ProfileCommand),
    Folder(FolderCommand),
    Split(SplitCommand),
    CommandBar(CommandBarCommand),
    Find(FindCommand),
    Preview(PreviewCommand),
    MiniPlayer(MiniPlayerCommand),
    Switcher(SwitcherCommand),
    Sidebar(SidebarCommand),
    Window(WindowCommand),
    Library(LibraryCommand),
    History(HistoryCommand),
    Download(DownloadCommand),
    Settings(SettingsCommand),
    Routing(RoutingCommand),
    Tweak(TweakCommand),
    Capture(CaptureCommand),
    Board(BoardCommand),
    Note(NoteCommand),
    Password(PasswordCommand),
    Site(SiteCommand),
    Prompt(PromptCommand),
    Import(ImportCommand),
    Welcome(WelcomeCommand),
    Toast(ToastCommand),
    /// The answer to [`Overlay::Confirm`](crate::state::Overlay::Confirm).
    Confirm(bool),
    /// Closes whatever floats above the page: Escape, or a press outside.
    Dismiss,
}

macro_rules! from_feature {
    ($($variant:ident($command:ty)),+ $(,)?) => {$(
        impl From<$command> for Command {
            fn from(command: $command) -> Self {
                Self::$variant(command)
            }
        }
    )+};
}

from_feature! {
    Tab(TabCommand),
    Space(SpaceCommand),
    Profile(ProfileCommand),
    Folder(FolderCommand),
    Split(SplitCommand),
    CommandBar(CommandBarCommand),
    Find(FindCommand),
    Preview(PreviewCommand),
    MiniPlayer(MiniPlayerCommand),
    Switcher(SwitcherCommand),
    Sidebar(SidebarCommand),
    Window(WindowCommand),
    Library(LibraryCommand),
    History(HistoryCommand),
    Download(DownloadCommand),
    Settings(SettingsCommand),
    Routing(RoutingCommand),
    Tweak(TweakCommand),
    Capture(CaptureCommand),
    Board(BoardCommand),
    Note(NoteCommand),
    Password(PasswordCommand),
    Site(SiteCommand),
    Prompt(PromptCommand),
    Import(ImportCommand),
    Welcome(WelcomeCommand),
    Toast(ToastCommand),
}
