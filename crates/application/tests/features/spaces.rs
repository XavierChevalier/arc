//! Spaces and profiles: going from one to another, creating, changing and deleting them.

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    reason = "a helper that fails fails its test"
)]

mod deleting;
mod editing;
mod profiles;
mod swiping;
mod switching;

use solstice_application::effect::{HistoryRequest, VaultRequest, WindowRequest};
use solstice_application::features::sidebar::{Renaming, SidebarCommand};
use solstice_application::features::spaces::{ProfileCommand, SpaceCommand, SpaceDraft};
use solstice_application::features::toasts::{Message, Problem};
use solstice_application::features::windows::WindowCommand;
use solstice_application::ports::engine::{EngineEvent, EngineRequest, StorageKind};
use solstice_application::ports::storage::HistoryDeletion;
use solstice_application::state::{LivePage, Overlay, Question};
use solstice_application::{Command, Effect};
use solstice_domain::ids::{ProfileId, SpaceId, TabId};
use solstice_domain::permissions::{PermissionDecision, PermissionKind};
use solstice_domain::theme::{PRESETS, Preset};
use solstice_domain::workspace::{ArchiveAfter, Destination, Space};
use solstice_testkit::browser::Browser;

fn spaces(browser: &Browser) -> Vec<&str> {
    let spaces = browser.state().workspace.spaces().iter();
    spaces.map(|space| space.name.as_str()).collect()
}

fn current(browser: &Browser) -> &Space {
    let space = browser.window().space;
    browser.state().workspace.space(space).unwrap()
}

fn draft(browser: &Browser) -> &SpaceDraft {
    match &browser.window().overlay {
        Some(Overlay::SpaceEditor(draft)) => draft,
        other => panic!("no editor is open: {other:?}"),
    }
}

fn change_draft(browser: &mut Browser, change: impl FnOnce(&mut SpaceDraft)) {
    let mut changed = draft(browser).clone();
    change(&mut changed);
    browser.send(SpaceCommand::Draft(Box::new(changed)));
}

/// Creates a space and shows it.
fn add_space(browser: &mut Browser, name: &str) -> SpaceId {
    browser.send(SpaceCommand::StartCreating);
    change_draft(browser, |draft| draft.name = name.into());
    browser.send(SpaceCommand::SaveDraft);
    assert_eq!(current(browser).name, name);
    browser.window().space
}

fn add_profile(browser: &mut Browser, name: &str) -> ProfileId {
    browser.send(ProfileCommand::Create { name: name.into() });
    browser.state().workspace.profiles().last().unwrap().id
}

fn problems(browser: &Browser) -> Vec<&Message> {
    let toasts = browser.window().toasts.iter();
    toasts.map(|toast| &toast.message).collect()
}

/// Home, Work and Travel, each with a tab; Home is on screen.
fn three_spaces() -> (Browser, [SpaceId; 3], [TabId; 3]) {
    let mut browser = Browser::new();
    let home = browser.window().space;
    let home_tab = browser.open("https://home.example/");
    let work = add_space(&mut browser, "Work");
    let work_tab = browser.open("https://work.example/");
    let travel = add_space(&mut browser, "Travel");
    let travel_tab = browser.open("https://travel.example/");
    browser.send(SpaceCommand::Switch(home));
    (
        browser,
        [home, work, travel],
        [home_tab, work_tab, travel_tab],
    )
}
