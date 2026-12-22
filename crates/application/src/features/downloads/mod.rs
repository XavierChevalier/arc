//! Files coming from the web.

use crate::core::Context;
use crate::ports::engine::EngineEvent;
use crate::reply::Reply;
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
    Reveal(DownloadId),
    /// Takes it off the list; the file stays.
    Remove(DownloadId),
    ClearFinished,
}

/// What is known about a transfer while it lasts; never saved.
#[derive(Clone, Debug)]
pub struct Transfer {
    pub tab: Option<TabId>,
    pub danger: Option<Danger>,
    pub(crate) meter: TransferMeter,
}

/// Newest first.
#[derive(Clone, Debug, Default)]
pub struct Transfers(pub(crate) BTreeMap<DownloadId, Transfer>);

impl Transfers {
    pub fn get(&self, download: DownloadId) -> Option<&Transfer> {
        self.0.get(&download)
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
}

pub(crate) fn handle(ctx: &mut Context<'_>, command: DownloadCommand) {
    let _ = (ctx, command);
}

pub(crate) fn on_engine(ctx: &mut Context<'_>, fact: &EngineEvent) {
    let _ = (ctx, fact);
}

pub(crate) fn on_reply(ctx: &mut Context<'_>, download: DownloadId, reply: Reply) {
    let _ = (ctx, download, reply);
}
