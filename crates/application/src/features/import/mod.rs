//! Bringing data from another browser, and the welcome page of the first launch.

use crate::asks::Purpose;
use crate::core::Context;
use crate::reply::Reply;
use solstice_domain::importing::{ImportError, ImportFormat, ImportedData};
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
    let _ = (ctx, command);
}

pub(crate) fn handle_welcome(ctx: &mut Context<'_>, command: WelcomeCommand) {
    let _ = (ctx, command);
}

pub(crate) fn on_reply(ctx: &mut Context<'_>, purpose: &Purpose, reply: Reply) {
    let _ = (ctx, purpose, reply);
}
