//! Pages on paper, or as documents.

use crate::asks::Purpose;
use crate::core::Context;
use crate::effect::{Effect, FileRequest, SystemRequest};
use crate::features::tabs;
use crate::features::toasts::{Message, Problem};
use crate::ports::engine::EngineRequest;
use crate::ports::system::{FileDialog, FileDialogKind};
use crate::reply::Reply;
use solstice_domain::ids::TabId;
use solstice_domain::library::sanitize_file_name;
use solstice_domain::shortcuts::{self, ids};
use std::path::PathBuf;

pub(super) fn print(ctx: &mut Context<'_>, tab: TabId) {
    if let Some(live) = ctx.state.pages.get_mut(&tab) {
        live.printing = true;
        ctx.engine(EngineRequest::Print { tab });
    }
}

/// The page is ready for the printer. A page may ask by itself, but only while the user sees it.
pub(super) fn ready(ctx: &mut Context<'_>, tab: TabId, path: PathBuf) {
    let is_shown = ctx.state.shown_in(tab).is_some();
    let live = ctx.state.pages.get_mut(&tab);
    let is_wanted = live.is_some_and(|live| std::mem::take(&mut live.printing) || is_shown);
    if is_wanted {
        ctx.system(SystemRequest::PrintFile(path));
    } else {
        ctx.effect(Effect::File(FileRequest::Delete(path)));
    }
}

pub(super) fn ask_place(ctx: &mut Context<'_>, tab: TabId) {
    let settings = &ctx.state.settings;
    let directory = settings.download_directory.clone();
    let directory = directory.unwrap_or_else(|| ctx.state.environment.downloads.clone());
    let file_name = sanitize_file_name(&format!("{}.pdf", tabs::title_of(ctx.state, tab)));
    let label = shortcuts::action(ids::SAVE_PDF).map_or("", |action| action.label_key);
    let dialog = FileDialog {
        kind: FileDialogKind::Save { file_name },
        title: ctx.words.action(ctx.state.language(), label, None),
        directory: Some(directory),
        filters: Vec::new(),
    };
    let ask = ctx.ask(Purpose::PdfPlace(tab));
    ctx.system(SystemRequest::ShowDialog { ask, dialog });
}

pub(crate) fn on_pdf_place(ctx: &mut Context<'_>, tab: TabId, reply: Reply) {
    if let Reply::Files(paths) = reply
        && let Some(path) = paths.into_iter().next()
    {
        ctx.engine(EngineRequest::SavePdf { tab, path });
    }
}

pub(super) fn saved(ctx: &mut Context<'_>, path: PathBuf, succeeded: bool) {
    ctx.say(if succeeded {
        Message::PdfSaved { path }
    } else {
        Message::Problem(Problem::PdfFailed)
    });
}
