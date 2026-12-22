//! Bringing data from another browser, and the welcome page of the first launch.

mod export;
mod planting;
mod welcome;

pub(crate) use welcome::show_welcome;

use crate::asks::Purpose;
use crate::core::Context;
use crate::effect::{Effect, FileRequest, SystemRequest};
use crate::features::toasts::{Message, Problem};
use crate::internal_page::{InternalPage, SettingsSection};
use crate::ports::system::{FileDialog, FileDialogKind};
use crate::reply::Reply;
use solstice_domain::importing::{
    ImportError, ImportFormat, ImportedData, MAX_IMPORT_BYTES, parse_any_import,
};
use std::path::PathBuf;

#[derive(Clone, Debug, PartialEq)]
pub enum ImportCommand {
    /// Looks for browsers installed on this computer.
    LookForBrowsers,
    /// Reads the data of one of them.
    From(PathBuf),
    ChooseFile,
    /// Adds what was read to the workspace.
    Confirm,
    Cancel,
    /// Writes every pinned tab and favourite in a bookmark file.
    Export,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WelcomeCommand {
    Next,
    Back,
    Finish,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum WelcomeStep {
    #[default]
    Hello,
    Colors,
    Import,
    Privacy,
    Ready,
}

/// A browser found on this computer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImportSource {
    /// Such as "Chromium, Work".
    pub name: String,
    pub path: PathBuf,
    pub format: ImportFormat,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Import {
    /// `None` until the search is done.
    pub sources: Option<Vec<ImportSource>>,
    pub is_looking: bool,
    /// Read and waiting for a confirmation.
    pub ready: Option<ImportedData>,
    pub reading: bool,
    pub problem: Option<ImportProblem>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImportProblem {
    Unreadable,
    Refused(ImportError),
}

pub(crate) fn handle(ctx: &mut Context<'_>, command: ImportCommand) {
    match command {
        ImportCommand::LookForBrowsers => {
            ctx.state.import.is_looking = true;
            ctx.effect(Effect::File(FileRequest::LookForBrowsers));
        }
        ImportCommand::From(path) => read(ctx, path),
        ImportCommand::ChooseFile => choose_file(ctx),
        ImportCommand::Confirm => {
            if let Some(data) = ctx.state.import.ready.take() {
                planting::plant(ctx, data);
            }
        }
        ImportCommand::Cancel => start_over(ctx),
        ImportCommand::Export => export::ask_place(ctx),
    }
}

pub(crate) fn handle_welcome(ctx: &mut Context<'_>, command: WelcomeCommand) {
    welcome::handle(ctx, command);
}

pub(crate) fn on_reply(ctx: &mut Context<'_>, purpose: &Purpose, reply: Reply) {
    match (purpose, reply) {
        (Purpose::ImportFile, Reply::Files(paths)) => {
            if let Some(path) = paths.into_iter().next() {
                read(ctx, path);
            }
        }
        (Purpose::ImportFile, Reply::Read(bytes)) => receive(ctx, &bytes),
        (Purpose::ImportFile, Reply::Refused(_)) => {
            let import = &mut ctx.state.import;
            import.reading = false;
            import.problem = Some(ImportProblem::Unreadable);
        }
        (Purpose::ExportPlace, Reply::Files(paths)) => {
            if let Some(path) = paths.into_iter().next() {
                export::write(ctx, path);
            }
        }
        (Purpose::ExportPlace, Reply::Written(path)) => {
            ctx.say(Message::BookmarksExported { path });
        }
        (Purpose::ExportPlace, Reply::Refused(reason)) => {
            ctx.say(Message::Problem(Problem::System(reason)));
        }
        _ => {}
    }
}

pub(crate) fn found(ctx: &mut Context<'_>, sources: Vec<ImportSource>) {
    ctx.state.import.sources = Some(sources);
    ctx.state.import.is_looking = false;
}

/// The page looks for the browsers by itself, however the user came there.
pub(crate) fn settle(ctx: &mut Context<'_>) {
    let import = &ctx.state.import;
    let is_unknown = import.sources.is_none() && !import.is_looking;
    if is_unknown
        && ctx
            .state
            .shows(InternalPage::Settings(SettingsSection::Import))
    {
        handle(ctx, ImportCommand::LookForBrowsers);
    }
}

fn choose_file(ctx: &mut Context<'_>) {
    let language = ctx.state.language();
    let title = ctx.words.action(language, "action.import-data", None);
    let ask = ctx.ask(Purpose::ImportFile);
    let dialog = FileDialog {
        kind: FileDialogKind::OpenFile,
        title,
        directory: None,
        // The files of some browsers have no extension: a filter would hide them.
        filters: Vec::new(),
    };
    ctx.system(SystemRequest::ShowDialog { ask, dialog });
}

fn read(ctx: &mut Context<'_>, path: PathBuf) {
    if ctx.state.import.reading {
        return;
    }
    start_over(ctx);
    ctx.state.import.reading = true;
    let ask = ctx.ask(Purpose::ImportFile);
    let limit = MAX_IMPORT_BYTES;
    ctx.effect(Effect::File(FileRequest::Read { ask, path, limit }));
}

/// The browsers found stay: only the file is forgotten.
fn start_over(ctx: &mut Context<'_>) {
    ctx.state.asks.withdraw(&Purpose::ImportFile);
    let import = &mut ctx.state.import;
    import.ready = None;
    import.reading = false;
    import.problem = None;
}

fn receive(ctx: &mut Context<'_>, bytes: &[u8]) {
    let import = &mut ctx.state.import;
    import.reading = false;
    match parse_any_import(&String::from_utf8_lossy(bytes)) {
        Ok((_, data)) => import.ready = Some(data),
        Err(error) => import.problem = Some(ImportProblem::Refused(error)),
    }
}
