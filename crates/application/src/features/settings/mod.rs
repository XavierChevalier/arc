//! Preferences, search engines and shortcuts.

mod engines;
mod form;
mod profiles;
mod rules;
mod shortcuts;
mod sites;
mod values;

pub use form::{EngineForm, ProfileForm, RuleDraft, RuleForm, SettingsForm, SiteForm};

use crate::asks::Purpose;
use crate::core::Context;
use crate::effect::SystemRequest;
use crate::features::library::Clearing;
use crate::features::tabs;
use crate::features::toasts::{Message, Problem};
use crate::internal_page::{InternalPage, SettingsSection};
use crate::ports::system::{DefaultBrowser, FileDialog, FileDialogKind};
use crate::ports::vocabulary::Text;
use crate::reply::Reply;
use solstice_domain::ids::{ProfileId, RuleId};
use solstice_domain::settings::{EngineDraft, Settings};
use solstice_domain::shortcuts::{KeyPress, Keymap, Platform, Shortcut};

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
    /// Takes the last keys pressed from the action that has them.
    TakeShortcut,
    /// The action keeps no shortcut.
    RemoveShortcut(&'static str),
    ResetShortcut(&'static str),
    ResetShortcuts,
    /// Keeps the actions whose name or keys match.
    SearchShortcuts(String),
    /// Opens the form of a rule for links, empty or filled with an existing one.
    EditRule(Option<RuleId>),
    DraftRule(RuleDraft),
    SaveRule,
    CancelRule,
    /// Opens the field with the name of a profile, empty or filled with that of an existing one.
    EditProfile(Option<ProfileId>),
    DraftProfile(String),
    SaveProfile,
    CancelProfile,
    /// A site where trackers are let through, as it is typed.
    DraftException(String),
    AddException,
    /// What the button that clears data is about to forget.
    ChooseClearing(Clearing),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Recording {
    pub action: &'static str,
    /// The last keys pressed, when they were refused.
    pub keys: Option<Shortcut>,
    /// Why they were.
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
    match command {
        SettingsCommand::Open(section) => {
            tabs::show_internal(ctx, InternalPage::Settings(section));
        }
        SettingsCommand::Replace(wanted) => replace(ctx, *wanted),
        SettingsCommand::ChooseDownloadDirectory => choose_directory(ctx),
        SettingsCommand::MakeDefaultBrowser => {
            ctx.state.settings_form.becoming_default = true;
            ctx.system(SystemRequest::BecomeDefaultBrowser);
        }
        SettingsCommand::EditEngine(id) => engines::edit(ctx, id),
        SettingsCommand::DraftEngine(draft) => engines::draft(ctx, draft),
        SettingsCommand::SaveEngine => engines::save(ctx),
        SettingsCommand::CancelEngine => ctx.state.settings_form.engine = None,
        SettingsCommand::RemoveEngine(id) => engines::remove(ctx, &id),
        SettingsCommand::RecordShortcut(action) => shortcuts::record(ctx, action),
        SettingsCommand::CancelRecording => ctx.state.settings_form.recording = None,
        SettingsCommand::KeysPressed(press) => shortcuts::pressed(ctx, press),
        SettingsCommand::TakeShortcut => shortcuts::take(ctx),
        SettingsCommand::RemoveShortcut(action) => shortcuts::remove(ctx, action),
        SettingsCommand::ResetShortcut(action) => shortcuts::reset(ctx, action),
        SettingsCommand::ResetShortcuts => {
            change(ctx, |settings| settings.shortcut_overrides.clear());
        }
        SettingsCommand::SearchShortcuts(query) => {
            ctx.state.settings_form.shortcut_query = query;
        }
        SettingsCommand::EditRule(id) => rules::edit(ctx, id),
        SettingsCommand::DraftRule(draft) => rules::draft(ctx, draft),
        SettingsCommand::SaveRule => rules::save(ctx),
        SettingsCommand::CancelRule => ctx.state.settings_form.rule = None,
        SettingsCommand::EditProfile(id) => profiles::edit(ctx, id),
        SettingsCommand::DraftProfile(name) => profiles::draft(ctx, name),
        SettingsCommand::SaveProfile => profiles::save(ctx),
        SettingsCommand::CancelProfile => ctx.state.settings_form.profile = None,
        SettingsCommand::DraftException(text) => sites::draft(ctx, text),
        SettingsCommand::AddException => sites::add(ctx),
        SettingsCommand::ChooseClearing(chosen) => {
            ctx.state.settings_form.clearing = Some(chosen);
        }
    }
}

/// What follows from what is on screen, however it came there.
pub(crate) fn settle(ctx: &mut Context<'_>) {
    if ctx.state.settings_form.recording.is_some() {
        shortcuts::settle(ctx);
    }
}

/// Changes a copy of the settings, then makes them the current ones.
fn change(ctx: &mut Context<'_>, change: impl FnOnce(&mut Settings)) {
    let mut wanted = (*ctx.state.settings).clone();
    change(&mut wanted);
    replace(ctx, wanted);
}

fn replace(ctx: &mut Context<'_>, wanted: Settings) {
    let wanted = values::in_range(wanted, ctx.state);
    // Writing them, even unchanged, would save them again.
    if *ctx.state.settings != wanted {
        *ctx.state.settings = wanted;
        let platform = ctx.state.environment.platform;
        ctx.state.keymap = Keymap::new(platform, &ctx.state.settings.shortcut_overrides);
    }
}

fn choose_directory(ctx: &mut Context<'_>) {
    let ask = ctx.ask(Purpose::DownloadDirectory);
    let chosen = ctx.state.settings.download_directory.clone();
    let directory = chosen.unwrap_or_else(|| ctx.state.environment.downloads.clone());
    let title = ctx.text(&Text::ChooseDownloadFolder);
    ctx.system(SystemRequest::ShowDialog {
        ask,
        dialog: FileDialog {
            kind: FileDialogKind::OpenDirectory,
            title,
            directory: Some(directory),
            filters: Vec::new(),
        },
    });
}

pub(crate) fn on_directory(ctx: &mut Context<'_>, reply: Reply) {
    if let Reply::Files(paths) = reply
        && let Some(chosen) = paths.into_iter().next()
    {
        change(ctx, |settings| settings.download_directory = Some(chosen));
    }
}

/// The system says whether links open here, which is only news to a user who was waiting for it.
pub(crate) fn on_default_browser(ctx: &mut Context<'_>, answer: DefaultBrowser) {
    ctx.state.default_browser = answer;
    if !std::mem::take(&mut ctx.state.settings_form.becoming_default) {
        return;
    }
    if answer == DefaultBrowser::Yes {
        ctx.say(Message::DefaultBrowser);
    } else if ctx.state.environment.platform != Platform::MacOs {
        // macOS asks the user itself: whoever just said no does not need to hear it.
        ctx.say(Message::Problem(Problem::NotDefaultBrowser));
    }
}
