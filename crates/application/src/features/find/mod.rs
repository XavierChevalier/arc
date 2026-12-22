//! Finding words in the page on screen, or in the preview over it. The bar is open while the page
//! has a [`FindState`](solstice_domain::page::FindState).

use crate::core::Context;
use crate::ports::engine::{EngineEvent, EngineRequest};
use solstice_domain::ids::TabId;
use solstice_domain::page::FindState;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FindCommand {
    /// Again while it is open: selects the text.
    Open,
    Close,
    SetQuery(String),
    Next,
    Previous,
}

pub(crate) fn handle(ctx: &mut Context<'_>, command: FindCommand) {
    let window = ctx.window();
    let Some(tab) = window.and_then(|window| ctx.state.seen_tab(window)) else {
        return;
    };
    match command {
        FindCommand::Open => open(ctx, tab),
        FindCommand::Close => {
            close(ctx, tab);
        }
        FindCommand::SetQuery(query) => search(ctx, tab, query),
        FindCommand::Next => step(ctx, tab, true),
        FindCommand::Previous => step(ctx, tab, false),
    }
}

/// The bar of a page, open or not. `None` when there is nothing to search in.
fn bar<'a>(ctx: &'a mut Context<'_>, tab: TabId) -> Option<&'a mut Option<FindState>> {
    let page = &mut ctx.state.pages.get_mut(&tab)?.page;
    (!page.is_broken()).then_some(&mut page.find)
}

fn open(ctx: &mut Context<'_>, tab: TabId) {
    if let Some(bar) = bar(ctx, tab) {
        bar.get_or_insert_default();
    }
}

/// Tells whether the bar was open.
pub(crate) fn close(ctx: &mut Context<'_>, tab: TabId) -> bool {
    let was_open = bar(ctx, tab).and_then(Option::take).is_some();
    if was_open {
        ctx.engine(EngineRequest::StopFinding { tab });
    }
    was_open
}

/// The counts of the previous words stay until the engine tells the new ones, or the bar would
/// flicker at every letter.
fn search(ctx: &mut Context<'_>, tab: TabId, query: String) {
    let Some(find) = bar(ctx, tab).and_then(Option::as_mut) else {
        return;
    };
    if find.query == query {
        return;
    }
    if query.is_empty() {
        *find = FindState::default();
        ctx.engine(EngineRequest::StopFinding { tab });
        return;
    }
    find.query.clone_from(&query);
    ctx.engine(EngineRequest::Find {
        tab,
        query,
        forward: true,
        next: false,
    });
}

fn step(ctx: &mut Context<'_>, tab: TabId, forward: bool) {
    let query = bar(ctx, tab)
        .and_then(|bar| bar.as_ref())
        .map(|find| find.query.clone());
    match query {
        None => open(ctx, tab),
        Some(query) if query.is_empty() => {}
        Some(query) => ctx.engine(EngineRequest::Find {
            tab,
            query,
            forward,
            next: true,
        }),
    }
}

pub(crate) fn on_engine(ctx: &mut Context<'_>, fact: &EngineEvent) {
    if let EngineEvent::FindProgress {
        tab,
        current,
        total,
    } = fact
        && let Some(find) = bar(ctx, *tab).and_then(Option::as_mut)
        // Late counts of words that were erased since.
        && !find.query.is_empty()
    {
        find.current = *current;
        find.total = *total;
    }
}
