//! The archive and the history.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "a helper that fails fails its test"
)]

mod archive;
mod history;

use solstice_application::effect::HistoryRequest;
use solstice_application::event::StorageEvent;
use solstice_application::features::command_bar::CommandBarCommand;
use solstice_application::features::library::{Clearing, HistoryCommand, LibraryCommand};
use solstice_application::features::spaces::{ProfileCommand, SpaceCommand};
use solstice_application::features::toasts::{Message, Problem};
use solstice_application::features::windows::WindowCommand;
use solstice_application::internal_page::{InternalPage, LibrarySection};
use solstice_application::ports::engine::EngineRequest;
use solstice_application::ports::storage::{
    DocumentKey, HistoryCursor, HistoryDeletion, HistoryPage, HistoryQuery, StorageError,
};
use solstice_application::state::{Overlay, Question};
use solstice_application::{AskId, Command, Effect};
use solstice_domain::ids::{ProfileId, SpaceId, TabId};
use solstice_domain::library::{HistoryEntry, TimeRange};
use solstice_domain::time::{HOUR, Timestamp};
use solstice_domain::workspace::ArchiveReason;
use solstice_testkit::browser::Browser;

fn profile(browser: &Browser) -> ProfileId {
    browser.state().active_profile(browser.window()).unwrap()
}

fn page_on_screen(browser: &Browser) -> Option<InternalPage> {
    browser.state().internal_page(browser.active_tab()?)
}

fn new_space(browser: &mut Browser) -> SpaceId {
    browser.send(SpaceCommand::StartCreating);
    browser.send(SpaceCommand::SaveDraft);
    browser.window().space
}
