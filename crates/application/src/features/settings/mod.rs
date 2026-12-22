//! Preferences, search engines and shortcuts.

use crate::core::Context;
use crate::internal_page::SettingsSection;
use crate::reply::Reply;
use solstice_domain::settings::{EngineDraft, EngineError, Settings};
use solstice_domain::shortcuts::KeyPress;

#[derive(Clone, Debug, PartialEq)]
pub enum SettingsCommand {
    Open(SettingsSection),
    /// The view copies the settings, changes one and sends them back. Values that make no sense
    /// are brought back into range.
    Replace(Box<Settings>),
    ChooseDownloadDirectory,
    MakeDefaultBrowser,
    /// Opens the form, empty or filled with an existing engine.
    EditEngine(Option<String>),
    DraftEngine(EngineDraft),
    SaveEngine,
    CancelEngine,
    RemoveEngine(String),
    /// The next keys pressed become the shortcut of this action.
    RecordShortcut(&'static str),
    CancelRecording,
    /// The shell sends keys here while a shortcut is recorded.
    KeysPressed(KeyPress),
    /// The action keeps no shortcut.
    RemoveShortcut(&'static str),
    ResetShortcut(&'static str),
    ResetShortcuts,
}

/// What the settings page is in the middle of.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SettingsForm {
    pub engine: Option<EngineForm>,
    pub recording: Option<Recording>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct EngineForm {
    /// Id of the engine being changed; `None` for a new one.
    pub replacing: Option<String>,
    pub draft: EngineDraft,
    /// Shown after a first attempt to save.
    pub problem: Option<EngineError>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Recording {
    pub action: &'static str,
    /// Why the last keys were refused.
    pub problem: Option<RecordingProblem>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecordingProblem {
    /// The system or the page needs these keys.
    Reserved,
    /// Another action has them.
    TakenBy(&'static str),
}

pub(crate) fn handle(ctx: &mut Context<'_>, command: SettingsCommand) {
    let _ = (ctx, command);
}

pub(crate) fn on_directory(ctx: &mut Context<'_>, reply: Reply) {
    let _ = (ctx, reply);
}
