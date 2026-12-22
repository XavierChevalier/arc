//! Refreshing live folders. Each one has at most a request on its way, and a feed that does not
//! answer is asked less and less often.

use super::{Attempt, FeedProblem};
use crate::asks::Purpose;
use crate::core::Context;
use crate::effect::SystemRequest;
use crate::features::sidebar;
use crate::ports::system::{FetchError, FetchPurpose, FetchRequest, Fetched};
use solstice_domain::feeds::{Feed, FeedEntry, parse_feed};
use solstice_domain::ids::FolderId;
use solstice_domain::time::{DAY, MINUTE, Timestamp};
use solstice_domain::workspace::{FeedSource, Workspace};

/// Whatever the file of the user says, servers are left in peace this long.
const SHORTEST_INTERVAL: i64 = 5 * MINUTE;
/// Until when the interval doubles after each failure.
const LONGEST_INTERVAL: i64 = DAY;

pub(super) fn refresh_due(ctx: &mut Context<'_>) {
    forget_ordinary_folders(ctx);
    let state = &*ctx.state;
    let due: Vec<FolderId> = state
        .workspace
        .folders()
        .filter(|folder| {
            let attempt = state.feed_attempts.get(&folder.id);
            folder
                .feed
                .as_ref()
                .is_some_and(|feed| is_due(feed, attempt, ctx.now))
        })
        .map(|folder| folder.id)
        .collect();
    for folder in due {
        refresh(ctx, folder);
    }
}

fn is_due(feed: &FeedSource, last: Option<&Attempt>, now: Timestamp) -> bool {
    let Some(last) = last else {
        return true;
    };
    let usual = (i64::from(feed.refresh_minutes) * MINUTE).max(SHORTEST_INTERVAL);
    let doubled = usual.saturating_mul(1_i64 << last.failures.min(16));
    let interval = doubled.min(LONGEST_INTERVAL.max(usual));
    // A clock that was set back must not stop the refreshes.
    now < last.at || now.since(last.at) >= interval
}

pub(super) fn refresh(ctx: &mut Context<'_>, folder: FolderId) {
    let Some(url) = feed_of(&ctx.state.workspace, folder).map(|feed| feed.url.clone()) else {
        return;
    };
    let status = ctx.state.feeds.entry(folder).or_default();
    if std::mem::replace(&mut status.refreshing, true) {
        return;
    }
    fetch(ctx, Purpose::Feed(folder), url, None);
}

pub(super) fn fetch(
    ctx: &mut Context<'_>,
    purpose: Purpose,
    url: String,
    from_page: Option<String>,
) {
    let ask = ctx.ask(purpose);
    let request = FetchRequest {
        url,
        purpose: FetchPurpose::Feed,
        from_page,
    };
    ctx.system(SystemRequest::Fetch { ask, request });
}

/// Nobody waits for these fetches any more.
pub(super) fn cancel(ctx: &mut Context<'_>, purpose: &Purpose) {
    for ask in ctx.state.asks.withdraw(purpose) {
        ctx.system(SystemRequest::CancelFetch(ask));
    }
}

pub(super) fn receive(
    ctx: &mut Context<'_>,
    folder: FolderId,
    result: Result<Fetched, FetchError>,
) {
    let read = result
        .map_err(|_| FeedProblem::Unreachable)
        .and_then(|page| read(&page));
    match read {
        Ok(feed) => update(ctx, folder, &feed.entries),
        Err(problem) => {
            let status = ctx.state.feeds.entry(folder).or_default();
            status.refreshing = false;
            status.problem = Some(problem);
            let before = ctx.state.feed_attempts.get(&folder);
            let failures = before.map_or(0, |attempt| attempt.failures) + 1;
            let attempt = Attempt {
                at: ctx.now,
                failures,
            };
            ctx.state.feed_attempts.insert(folder, attempt);
        }
    }
}

pub(super) fn read(page: &Fetched) -> Result<Feed, FeedProblem> {
    parse_feed(&page.bytes, &page.url).map_err(|_| FeedProblem::NotAFeed)
}

/// Brings a folder in step with what its feed says now.
pub(super) fn update(ctx: &mut Context<'_>, folder: FolderId, entries: &[FeedEntry]) {
    let now = ctx.now;
    let state = &mut *ctx.state;
    let sync = state
        .workspace
        .sync_live_folder(&mut state.ids, folder, entries, now);
    let status = state.feeds.entry(folder).or_default();
    status.refreshing = false;
    status.problem = None;
    status.refreshed_at = Some(now);
    let attempt = Attempt {
        at: now,
        failures: 0,
    };
    state.feed_attempts.insert(folder, attempt);
    // Refused when the folder is not live any more, and then forgotten at the next tick.
    if let Ok(sync) = sync {
        sidebar::tabs_left(ctx, &sync.removed);
    }
}

pub(super) fn stop(ctx: &mut Context<'_>, folder: FolderId) {
    // The folder may have left since the menu opened.
    let _ = ctx.state.workspace.set_feed(folder, None);
    forget_ordinary_folders(ctx);
}

/// Folders leave or stop being live in many ways. What is known about their feed goes with it.
pub(super) fn forget_ordinary_folders(ctx: &mut Context<'_>) {
    let state = &*ctx.state;
    let known = state.feeds.keys().chain(state.feed_attempts.keys());
    let ordinary: Vec<FolderId> = known
        .filter(|folder| feed_of(&state.workspace, **folder).is_none())
        .copied()
        .collect();
    for folder in ordinary {
        forget(ctx, folder);
    }
}

pub(super) fn forget(ctx: &mut Context<'_>, folder: FolderId) {
    ctx.state.feeds.remove(&folder);
    ctx.state.feed_attempts.remove(&folder);
    cancel(ctx, &Purpose::Feed(folder));
}

fn feed_of(workspace: &Workspace, folder: FolderId) -> Option<&FeedSource> {
    workspace.folder(folder)?.feed.as_ref()
}
