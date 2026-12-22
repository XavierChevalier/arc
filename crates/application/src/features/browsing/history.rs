//! Writing down where the user went. Nothing of private pages is.

use crate::core::Context;
use crate::effect::{Effect, HistoryRequest};
use crate::ports::engine::StorageKind;
use crate::ports::storage::{PageDetails, Visit};
use solstice_domain::ids::TabId;
use solstice_domain::library::{Arrival, recordable_url};

/// The address under which a page is remembered; `None` when it leaves no trace.
pub(crate) fn recordable(url: &str) -> Option<String> {
    recordable_url(Arrival {
        url,
        failed: false,
        redirected: false,
    })
}

/// Records the address a page just reached. Moving inside the page, or loading it again, is not
/// another visit.
pub(super) fn record(ctx: &mut Context<'_>, tab: TabId) {
    let at = ctx.now;
    let Some(live) = ctx.state.pages.get_mut(&tab) else {
        return;
    };
    let StorageKind::Persistent(profile) = live.storage else {
        return;
    };
    let address = recordable(&live.page.url);
    let is_same = match (&address, &live.recorded) {
        (Some(address), Some(recorded)) => document_of(address) == document_of(recorded),
        _ => false,
    };
    if is_same {
        return;
    }
    live.recorded.clone_from(&address);
    if let Some(url) = address {
        let title = live.title.clone();
        ctx.effect(Effect::History(HistoryRequest::Record(Visit {
            profile,
            url,
            title,
            at,
        })));
    }
}

/// Completes the last visit: titles and icons come after the page.
pub(super) fn describe(ctx: &mut Context<'_>, tab: TabId, details: PageDetails) {
    let Some(live) = ctx.state.page(tab) else {
        return;
    };
    if let (StorageKind::Persistent(profile), Some(url)) = (live.storage, live.recorded.clone()) {
        ctx.effect(Effect::History(HistoryRequest::Describe {
            profile,
            url,
            details,
        }));
    }
}

/// An address without the part that only points inside the document.
fn document_of(address: &str) -> &str {
    address.split_once('#').map_or(address, |(page, _)| page)
}
