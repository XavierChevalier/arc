//! Files coming from the web.

mod list;
mod messages;
mod offers;
mod progress;

pub(crate) use list::{settle, started, worth_saving};
pub(crate) use offers::{accept, refuse};

use crate::core::Context;
use crate::ports::engine::{EngineEvent, StorageKind};
use crate::reply::Reply;
use offers::Offer;
use solstice_domain::ids::{DownloadId, TabId};
use solstice_domain::library::{Danger, Download, TransferMeter};
use solstice_domain::time::Timestamp;
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DownloadCommand {
    Pause(DownloadId),
    Resume(DownloadId),
    Cancel(DownloadId),
    /// Starts again from the address.
    Retry(DownloadId),
    /// A file that can run code asks for confirmation first.
    Open(DownloadId),
    /// The user confirmed.
    OpenAnyway(DownloadId),
    Reveal(DownloadId),
    /// Takes it off the list; the file stays, unless it is still coming.
    Remove(DownloadId),
    ClearFinished,
}

/// What is known about a transfer while it lasts, from the moment the file is offered; never
/// saved.
#[derive(Clone, Debug)]
pub struct Transfer {
    pub tab: Option<TabId>,
    /// The address of the file. The tab may show another site by the time the user hears of it.
    pub source: String,
    pub danger: Option<Danger>,
    pub(crate) meter: TransferMeter,
}

/// The transfers of this session.
#[derive(Clone, Debug, Default)]
pub struct Transfers {
    lasting: BTreeMap<DownloadId, Transfer>,
    /// Files that have no place yet.
    offers: BTreeMap<DownloadId, Offer>,
    /// The storage of the page each file came from.
    origins: BTreeMap<DownloadId, StorageKind>,
    /// Downloads that start again, by address: the new one takes the place of the old one.
    retried: BTreeMap<String, DownloadId>,
}

impl Transfers {
    pub fn get(&self, download: DownloadId) -> Option<&Transfer> {
        self.lasting.get(&download)
    }

    /// Bytes per second.
    pub fn speed(&self, download: DownloadId, now: Timestamp) -> Option<f64> {
        self.get(download)?.meter.speed(now)
    }

    /// Milliseconds.
    pub fn time_left(&self, download: &Download, now: Timestamp) -> Option<i64> {
        self.get(download.id)?
            .meter
            .time_left(now, download.total_bytes)
    }

    /// Whether the file comes from a private window: nothing about it may be written down.
    pub fn is_private(&self, download: DownloadId) -> bool {
        matches!(self.origins.get(&download), Some(StorageKind::Ephemeral(_)))
    }
}

pub(crate) fn handle(ctx: &mut Context<'_>, command: DownloadCommand) {
    list::handle(ctx, &command);
}

pub(crate) fn on_engine(ctx: &mut Context<'_>, fact: &EngineEvent) {
    match fact {
        EngineEvent::DownloadOffered {
            download,
            tab,
            url,
            file_name,
            mime_type,
            total_bytes,
        } => {
            let offer = Offer {
                tab: *tab,
                url: url.clone(),
                file_name: file_name.clone(),
                mime_type: mime_type.clone(),
                total_bytes: *total_bytes,
            };
            offers::receive(ctx, *download, offer);
        }
        EngineEvent::DownloadProgress {
            download,
            received_bytes,
            total_bytes,
            state,
        } => progress::report(ctx, *download, *received_bytes, *total_bytes, *state),
        _ => {}
    }
}

pub(crate) fn on_reply(ctx: &mut Context<'_>, download: DownloadId, reply: Reply) {
    match reply {
        Reply::NotificationClicked => messages::show_list(ctx),
        reply => offers::place(ctx, download, reply),
    }
}
