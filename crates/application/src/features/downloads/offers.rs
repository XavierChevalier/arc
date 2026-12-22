//! From the moment a page offers a file to the moment the file has a place.

use super::messages;
use super::{Transfer, Transfers};
use crate::asks::Purpose;
use crate::core::Context;
use crate::effect::{Effect, FileRequest, SystemRequest};
use crate::features::prompts::{self, PageQuestion};
use crate::features::tabs;
use crate::ports::engine::EngineRequest;
use crate::ports::system::{FileDialog, FileDialogKind};
use crate::ports::vocabulary::Text;
use crate::reply::Reply;
use solstice_domain::ids::{DownloadId, TabId};
use solstice_domain::library::{
    self, Danger, Download, DownloadStatus, TransferMeter, danger_of, sanitize_file_name,
    unique_file_name,
};
use solstice_domain::shortcuts::Platform;
use std::path::{Path, PathBuf};

/// A file that has no place yet.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Offer {
    pub(super) tab: TabId,
    pub(super) url: String,
    pub(super) file_name: String,
    pub(super) mime_type: String,
    pub(super) total_bytes: Option<u64>,
}

pub(super) fn receive(ctx: &mut Context<'_>, download: DownloadId, mut offer: Offer) {
    let Some(storage) = ctx.state.page(offer.tab).map(|page| page.storage) else {
        // The page left first. It may have been a private one, whose files must not be listed.
        return ctx.engine(EngineRequest::CancelDownload(download));
    };
    // The name comes from the server: it may hide its nature, or lead to another directory.
    offer.file_name = sanitize_file_name(&offer.file_name);
    let danger = danger(ctx, &offer.file_name, &offer.mime_type);
    let tab = offer.tab;
    let question = danger.map(|_| PageQuestion::DangerousDownload {
        download,
        file_name: offer.file_name.clone(),
    });
    let transfers = &mut ctx.state.transfers;
    transfers.origins.insert(download, storage);
    let transfer = Transfer {
        tab: Some(tab),
        source: offer.url.clone(),
        danger,
        meter: TransferMeter::default(),
    };
    transfers.lasting.insert(download, transfer);
    transfers.offers.insert(download, offer);
    match question {
        Some(question) => prompts::ask(ctx, tab, question),
        None => accept(ctx, download),
    }
}

fn danger(ctx: &Context<'_>, file_name: &str, mime_type: &str) -> Option<Danger> {
    let platform = match ctx.state.environment.platform {
        Platform::MacOs => library::Platform::MacOs,
        Platform::Linux => library::Platform::Linux,
    };
    danger_of(file_name, mime_type, platform)
}

/// The user wants the file: looks for a place.
pub(crate) fn accept(ctx: &mut Context<'_>, download: DownloadId) {
    let Some(offer) = ctx.state.transfers.offers.get(&download) else {
        return;
    };
    let file_name = offer.file_name.clone();
    let directory = directory(ctx);
    let ask = ctx.ask(Purpose::DownloadPlace(download));
    if ctx.state.settings.ask_where_to_save {
        let dialog = FileDialog {
            kind: FileDialogKind::Save { file_name },
            title: ctx.text(&Text::SaveFile),
            directory: Some(directory),
            filters: Vec::new(),
        };
        ctx.system(SystemRequest::ShowDialog { ask, dialog });
    } else {
        let path = directory;
        ctx.effect(Effect::File(FileRequest::ListDirectory { ask, path }));
    }
}

pub(crate) fn refuse(ctx: &mut Context<'_>, download: DownloadId) {
    let offer = ctx.state.transfers.offers.get(&download);
    let tab = offer.map(|offer| offer.tab);
    ctx.state.transfers.forget_offer(download);
    ctx.engine(EngineRequest::CancelDownload(download));
    if let Some(tab) = tab {
        tabs::leave_after_file(ctx, tab);
    }
}

/// The file has a place, or the user changed their mind.
pub(super) fn place(ctx: &mut Context<'_>, download: DownloadId, reply: Reply) {
    let Some(offer) = ctx.state.transfers.offers.get(&download) else {
        // The page took its offer back while the dialog was open.
        return;
    };
    let chosen = match reply {
        Reply::Files(paths) => paths.into_iter().next(),
        Reply::Names(names) => {
            let directory = directory(ctx);
            let name = unique_file_name(&offer.file_name, taken(ctx, &directory, names));
            Some(directory.join(name))
        }
        _ => None,
    };
    match chosen {
        Some(path) => start(ctx, download, path),
        None => refuse(ctx, download),
    }
}

/// The names already used in a directory. Files still coming do not have theirs yet.
fn taken(ctx: &Context<'_>, directory: &Path, on_disk: Vec<String>) -> Vec<String> {
    let coming =
        ctx.state.downloads.iter().filter(|download| {
            download.is_unfinished() && download.path.parent() == Some(directory)
        });
    on_disk
        .into_iter()
        .chain(coming.map(|download| download.file_name.clone()))
        .collect()
}

fn directory(ctx: &Context<'_>) -> PathBuf {
    let chosen = ctx.state.settings.download_directory.clone();
    chosen.unwrap_or_else(|| ctx.state.environment.downloads.clone())
}

fn start(ctx: &mut Context<'_>, download: DownloadId, path: PathBuf) {
    let transfers = &mut ctx.state.transfers;
    let Some(offer) = transfers.offers.remove(&download) else {
        return;
    };
    let replaced = transfers.retried.remove(&offer.url);
    let was_dangerous = transfers
        .get(download)
        .is_some_and(|transfer| transfer.danger.is_some());
    let file_name = path
        .file_name()
        .map_or(offer.file_name, |name| name.to_string_lossy().into_owned());
    // The user may have given it a name that lets it run.
    let dangerous = was_dangerous || danger(ctx, &file_name, &offer.mime_type).is_some();
    ctx.engine(EngineRequest::AcceptDownload {
        download,
        path: path.clone(),
    });
    let downloads = &mut *ctx.state.downloads;
    downloads.retain(|other| Some(other.id) != replaced);
    downloads.insert(
        0,
        Download {
            id: download,
            url: offer.url,
            file_name: file_name.clone(),
            path,
            mime_type: offer.mime_type,
            received_bytes: 0,
            total_bytes: offer.total_bytes,
            status: DownloadStatus::InProgress,
            started_at: ctx.now,
            ended_at: None,
            dangerous,
        },
    );
    messages::started(ctx, download, file_name);
    tabs::leave_after_file(ctx, offer.tab);
}

impl Transfers {
    pub(super) fn is_offer(&self, download: DownloadId) -> bool {
        self.offers.contains_key(&download)
    }

    pub(super) fn forget_offer(&mut self, download: DownloadId) {
        self.offers.remove(&download);
        self.lasting.remove(&download);
        self.origins.remove(&download);
    }
}
