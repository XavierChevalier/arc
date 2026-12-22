//! What the engine says of the transfers.

use super::messages;
use crate::core::Context;
use crate::ports::engine::TransferState;
use solstice_domain::ids::DownloadId;
use solstice_domain::library::{Download, DownloadStatus};

pub(super) fn report(
    ctx: &mut Context<'_>,
    download: DownloadId,
    received: u64,
    total: Option<u64>,
    state: TransferState,
) {
    let status = status(state);
    if ctx.state.transfers.is_offer(download) {
        // The page closed, or the connection was lost, before the file had a place.
        if !is_going_on(status) {
            ctx.state.transfers.forget_offer(download);
        }
        return;
    }
    let mut downloads = ctx.state.downloads.iter();
    let Some(index) = downloads.position(|known| known.id == download) else {
        return;
    };
    let before = ctx.state.downloads[index].status;
    let now = ctx.now;
    let update = |known: &mut Download| {
        known.received_bytes = received;
        known.total_bytes = total.or(known.total_bytes);
        if status == DownloadStatus::Completed {
            known.total_bytes = Some(received);
        }
        known.status = status;
        known.ended_at = (!is_going_on(status)).then_some(now);
    };
    if before == status {
        let downloads = &mut ctx.state.downloads;
        downloads.update_quietly(|downloads| update(&mut downloads[index]));
    } else {
        update(&mut ctx.state.downloads[index]);
    }
    measure(ctx, download, received, before != status);
    if before != status {
        ended(ctx, index, status);
    }
}

/// A pause would count as slowness: the speed is measured again after each change.
fn measure(ctx: &mut Context<'_>, download: DownloadId, received: u64, changed: bool) {
    if let Some(transfer) = ctx.state.transfers.lasting.get_mut(&download) {
        if changed {
            transfer.meter.reset();
        }
        transfer.meter.record(ctx.now, received);
    }
}

fn ended(ctx: &mut Context<'_>, index: usize, status: DownloadStatus) {
    let Some(download) = ctx.state.downloads.get(index).cloned() else {
        return;
    };
    if !is_going_on(status) {
        ctx.state.transfers.lasting.remove(&download.id);
    }
    match status {
        DownloadStatus::Completed => messages::finished(ctx, &download),
        DownloadStatus::Interrupted => messages::failed(ctx, &download),
        DownloadStatus::Cancelled => messages::cancelled(ctx, &download),
        DownloadStatus::InProgress | DownloadStatus::Paused => {}
    }
}

const fn status(state: TransferState) -> DownloadStatus {
    match state {
        TransferState::Running => DownloadStatus::InProgress,
        TransferState::Paused => DownloadStatus::Paused,
        TransferState::Completed => DownloadStatus::Completed,
        TransferState::Cancelled => DownloadStatus::Cancelled,
        TransferState::Interrupted => DownloadStatus::Interrupted,
    }
}

const fn is_going_on(status: DownloadStatus) -> bool {
    matches!(status, DownloadStatus::InProgress | DownloadStatus::Paused)
}
