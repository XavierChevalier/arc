//! The pages visited in the profile of the current space. The list is loaded piece by piece from the
//! storage, and forgotten entries leave it at once.

use super::{Clearing, HistoryCommand, HistoryList};
use crate::asks::Purpose;
use crate::core::Context;
use crate::effect::{Effect, HistoryRequest};
use crate::features::toasts::{self, Message, Problem};
use crate::ports::engine::EngineRequest;
use crate::ports::storage::{
    HistoryCursor, HistoryDeletion, HistoryPage, HistoryQuery, StorageError,
};
use crate::state::{Question, WindowKind};
use solstice_domain::ids::ProfileId;
use solstice_domain::library::TimeRange;
use solstice_domain::web_address::host_of;

/// Entries asked at once: a few screens.
const PIECE: usize = 100;

/// Whose history the current window shows; `None` in a private one.
pub(super) fn profile(ctx: &Context<'_>) -> Option<ProfileId> {
    let window = ctx.window()?;
    let has_history = window.kind != WindowKind::Private;
    ctx.state.active_profile(window).filter(|_| has_history)
}

pub(super) fn search(ctx: &mut Context<'_>, text: String) {
    let Some(profile) = profile(ctx) else {
        // Nor does a private window show the one of the profile seen before.
        ctx.state.asks.withdraw(&Purpose::HistoryList);
        ctx.state.library.history = HistoryList::default();
        return;
    };
    let list = &mut ctx.state.library.history;
    if list.profile != Some(profile) {
        *list = HistoryList::default();
        list.profile = Some(profile);
    }
    list.query = text;
    // The previous results stay in sight until the answer comes.
    list.next = None;
    ask(ctx, profile, None);
}

pub(super) fn reload(ctx: &mut Context<'_>) {
    let query = ctx.state.library.history.query.clone();
    search(ctx, query);
}

pub(super) fn load_more(ctx: &mut Context<'_>) {
    let list = &ctx.state.library.history;
    if let (Some(profile), Some(next), false) = (list.profile, list.next, list.loading) {
        ask(ctx, profile, Some(next));
    }
}

fn ask(ctx: &mut Context<'_>, profile: ProfileId, after: Option<HistoryCursor>) {
    ctx.state.asks.withdraw(&Purpose::HistoryList);
    let ask = ctx.ask(Purpose::HistoryList);
    let list = &mut ctx.state.library.history;
    list.loading = true;
    let query = HistoryQuery {
        profile,
        text: list.query.clone(),
        limit: PIECE,
        after,
    };
    ctx.effect(Effect::History(HistoryRequest::Search { ask, query }));
}

/// The answer to the last search: those before were withdrawn.
pub(super) fn receive(ctx: &mut Context<'_>, page: HistoryPage) {
    let list = &mut ctx.state.library.history;
    if list.next.is_none() {
        list.entries.clear();
    }
    list.entries.extend(page.entries);
    list.next = page.next;
    list.loading = false;
}

/// The storage works on its own, and says afterwards that the history did not change: what was
/// announced in the meantime is not true.
pub(crate) fn refused(ctx: &mut Context<'_>, error: StorageError) {
    toasts::retract(ctx, |message| {
        matches!(
            message,
            Message::DataCleared | Message::HistoryImported { .. }
        )
    });
    ctx.say(Message::Problem(Problem::HistoryUnchanged(error)));
}

/// The list of a profile that is going away, and the answer that may be on its way.
pub(crate) fn forget_list(ctx: &mut Context<'_>, profile: ProfileId) {
    if ctx.state.library.history.profile == Some(profile) {
        ctx.state.asks.withdraw(&Purpose::HistoryList);
        ctx.state.library.history = HistoryList::default();
    }
}

pub(super) fn delete(ctx: &mut Context<'_>, id: i64) {
    if let Some(profile) = profile(ctx) {
        let entries = &mut ctx.state.library.history.entries;
        entries.retain(|entry| entry.id != id);
        forget(ctx, profile, HistoryDeletion::Entry(id));
    }
}

/// Sub-domains go with their host, on disk as on screen.
pub(super) fn delete_host(ctx: &mut Context<'_>, host: String) {
    let Some(profile) = profile(ctx) else {
        return;
    };
    let inside = format!(".{host}");
    let concerned = |url: &str| {
        host_of(url).is_some_and(|visited| visited == host || visited.ends_with(&inside))
    };
    let entries = &mut ctx.state.library.history.entries;
    entries.retain(|entry| !concerned(&entry.url));
    forget(ctx, profile, HistoryDeletion::Host(host));
}

fn forget(ctx: &mut Context<'_>, profile: ProfileId, what: HistoryDeletion) {
    ctx.effect(Effect::History(HistoryRequest::Delete { profile, what }));
}

pub(super) fn ask_to_clear(ctx: &mut Context<'_>, what: Clearing) {
    let is_something = what.history || what.site_data || what.cache;
    if is_something && profile(ctx).is_some() {
        ctx.confirm(Question::ClearData, HistoryCommand::ClearConfirmed(what));
    }
}

pub(super) fn clear(ctx: &mut Context<'_>, what: Clearing) {
    let Some(profile) = profile(ctx) else {
        return;
    };
    if what.history {
        let bounds = what.range.bounds(ctx.now);
        let deletion = match what.range {
            TimeRange::All => HistoryDeletion::Everything,
            _ => HistoryDeletion::Range {
                from: bounds.start,
                until: bounds.end,
            },
        };
        forget(ctx, profile, deletion);
        if ctx.state.library.history.profile == Some(profile) {
            reload(ctx);
        }
    }
    // The engine has notes of its own on the visited sites: it is told even if it is only that.
    let every_visit = what.history && what.range == TimeRange::All;
    if what.site_data || what.cache || every_visit {
        ctx.engine(EngineRequest::ClearData {
            profile,
            origin: None,
            cookies: what.site_data,
            cache: what.cache,
        });
    }
    ctx.say(Message::DataCleared);
}
