//! The list of files, and what the user does with it.

use super::DownloadCommand;
use crate::core::Context;
use crate::effect::{Effect, SystemRequest};
use crate::features::tabs;
use crate::ports::engine::EngineRequest;
use crate::ports::storage::DocumentKey;
use crate::state::{Question, State, WindowKind};
use solstice_domain::ids::{DownloadId, TabId};
use solstice_domain::library::{Download, DownloadStatus};
use solstice_domain::page::Disposition;

pub(super) fn handle(ctx: &mut Context<'_>, command: &DownloadCommand) {
    use DownloadCommand as C;
    match command {
        C::Pause(id) if has_status(ctx, *id, &[DownloadStatus::InProgress]) => {
            ctx.engine(EngineRequest::PauseDownload(*id));
        }
        C::Resume(id) if has_status(ctx, *id, &[DownloadStatus::Paused]) => {
            ctx.engine(EngineRequest::ResumeDownload(*id));
        }
        C::Cancel(id) if find(ctx, *id).is_some_and(Download::is_unfinished) => {
            ctx.engine(EngineRequest::CancelDownload(*id));
        }
        C::Pause(_) | C::Resume(_) | C::Cancel(_) => {}
        C::Retry(id) => retry(ctx, *id),
        C::Open(id) => open(ctx, *id),
        C::OpenAnyway(id) => {
            if let Some(download) = arrived(ctx, *id) {
                let path = download.path.clone();
                ctx.system(SystemRequest::OpenFile(path));
            }
        }
        C::Reveal(id) => {
            if let Some(download) = arrived(ctx, *id) {
                let path = download.path.clone();
                ctx.system(SystemRequest::RevealFile(path));
            }
        }
        C::Remove(id) => remove(ctx, *id),
        C::ClearFinished => {
            ctx.state.downloads.retain(Download::is_unfinished);
            ctx.effect(Effect::ForgetPrevious(DocumentKey::Downloads));
        }
    }
}

fn find<'a>(ctx: &'a Context<'_>, id: DownloadId) -> Option<&'a Download> {
    ctx.state
        .downloads
        .iter()
        .find(|download| download.id == id)
}

fn has_status(ctx: &Context<'_>, id: DownloadId, wanted: &[DownloadStatus]) -> bool {
    find(ctx, id).is_some_and(|download| wanted.contains(&download.status))
}

/// The file, if all of it is there.
fn arrived<'a>(ctx: &'a Context<'_>, id: DownloadId) -> Option<&'a Download> {
    find(ctx, id).filter(|download| download.status == DownloadStatus::Completed)
}

fn open(ctx: &mut Context<'_>, id: DownloadId) {
    let Some(download) = arrived(ctx, id) else {
        return;
    };
    if download.dangerous {
        let file_name = download.file_name.clone();
        let question = Question::OpenDangerousFile { file_name };
        ctx.confirm(question, DownloadCommand::OpenAnyway(id));
    } else {
        ctx.run(DownloadCommand::OpenAnyway(id));
    }
}

fn remove(ctx: &mut Context<'_>, id: DownloadId) {
    let Some(download) = find(ctx, id) else {
        return;
    };
    if download.is_unfinished() {
        ctx.engine(EngineRequest::CancelDownload(id));
        ctx.state.transfers.lasting.remove(&id);
    }
    ctx.state.downloads.retain(|download| download.id != id);
    ctx.effect(Effect::ForgetPrevious(DocumentKey::Downloads));
}

/// Asks for the address again. The new offer goes through the same questions as any other.
fn retry(ctx: &mut Context<'_>, id: DownloadId) {
    if !has_status(
        ctx,
        id,
        &[DownloadStatus::Cancelled, DownloadStatus::Interrupted],
    ) {
        return;
    }
    let Some(url) = find(ctx, id).map(|download| download.url.clone()) else {
        return;
    };
    ctx.state.transfers.retried.insert(url.clone(), id);
    match page_like(ctx.state, id) {
        Some(tab) => ctx.engine(EngineRequest::Download { tab, url }),
        // The engine only fetches files for a page: this one has nothing else to show.
        None => {
            tabs::open(ctx, &url, Disposition::BackgroundTab);
        }
    }
}

/// The page used last that has the same cookies as the one the file came from.
fn page_like(state: &State, download: DownloadId) -> Option<TabId> {
    let origin = state.transfers.origins.get(&download).copied();
    state
        .pages
        .iter()
        .filter(|(_, page)| match origin {
            Some(storage) => page.storage == storage,
            None => !page.is_private(),
        })
        .max_by_key(|(_, page)| page.shown_at)
        .map(|(tab, _)| *tab)
}

/// Transfers do not survive the end of the browser, but the list tells what became of them.
pub(crate) fn started(ctx: &mut Context<'_>) {
    if !ctx.state.downloads.iter().any(Download::is_unfinished) {
        return;
    }
    let now = ctx.now;
    let unfinished = ctx.state.downloads.iter_mut();
    for download in unfinished.filter(|download| download.is_unfinished()) {
        download.status = DownloadStatus::Interrupted;
        download.ended_at = Some(now);
    }
}

/// Once the last private window is closed, nothing remains of its files but the files.
pub(crate) fn settle(ctx: &mut Context<'_>) {
    let mut windows = ctx.state.windows.values();
    if windows.any(|window| window.kind == WindowKind::Private) {
        return;
    }
    let transfers = &ctx.state.transfers;
    let private = |id: &DownloadId| transfers.is_private(*id);
    let forgotten: Vec<_> = transfers.origins.keys().copied().filter(private).collect();
    for id in forgotten {
        if find(ctx, id).is_some() {
            remove(ctx, id);
        } else if ctx.state.transfers.is_offer(id) {
            ctx.engine(EngineRequest::CancelDownload(id));
        }
        ctx.state.transfers.forget_offer(id);
    }
}

/// The list, without what belongs to private windows.
pub(crate) fn worth_saving(state: &State) -> Vec<Download> {
    let downloads = state.downloads.iter();
    downloads
        .filter(|download| !state.transfers.is_private(download.id))
        .cloned()
        .collect()
}
