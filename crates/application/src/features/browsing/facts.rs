//! Keeps pages, and the rows that stand for them, up to date with what the engine reports.

use super::{PageMenu, close_menu, fullscreen, history, links, paper, zoom};
use crate::core::Context;
use crate::features::tabs::{self, Farewell};
use crate::ports::engine::{ContextTarget, EngineEvent};
use crate::ports::storage::PageDetails;
use crate::state::{Arrival, LivePage};
use solstice_domain::ids::TabId;
use solstice_domain::page::{ConnectionSecurity, PageError};
use solstice_domain::web_address::same_site;

pub(crate) fn on_engine(ctx: &mut Context<'_>, fact: &EngineEvent) {
    match fact {
        EngineEvent::TitleChanged { tab, title } => titled(ctx, *tab, title),
        EngineEvent::FaviconChanged { tab, url } => illustrated(ctx, *tab, url.as_ref()),
        EngineEvent::Navigated {
            tab,
            url,
            in_page,
            security,
        } => arrived(ctx, *tab, url, *in_page, *security),
        EngineEvent::LoadFailed {
            tab,
            code,
            name,
            url,
        } => {
            let error = PageError {
                code: *code,
                name: name.clone(),
                url: url.clone(),
            };
            failed(ctx, *tab, error);
        }
        EngineEvent::LoadingChanged { tab, loading, .. } => {
            note(ctx, fact);
            let live = ctx.state.page(*tab);
            if !loading && live.is_some_and(|live| !live.page.is_broken()) {
                // By now a page that has a title told it.
                tabs::tell_title(ctx.state, *tab);
            }
        }
        EngineEvent::Crashed { tab } => crashed(ctx, *tab),
        EngineEvent::Closed { tab } => tabs::closed(ctx, *tab),
        EngineEvent::ClosedByPage { tab } => tabs::ask_to_close(ctx, *tab, Farewell::Forget),
        EngineEvent::OpenRequested {
            opener,
            url,
            disposition,
            user_gesture,
        } => links::open_requested(ctx, *opener, url, *disposition, *user_gesture),
        EngineEvent::ContextMenu { tab, target } => open_menu(ctx, *tab, target),
        EngineEvent::FullscreenChanged { tab, fullscreen } => {
            fullscreen::changed(ctx, *tab, *fullscreen);
        }
        EngineEvent::ZoomChanged { tab, factor } => zoom::show_at(ctx, *tab, *factor),
        EngineEvent::PrintReady { tab, path } => paper::ready(ctx, *tab, path.clone()),
        EngineEvent::PdfSaved {
            path, succeeded, ..
        } => paper::saved(ctx, path.clone(), *succeeded),
        _ => note(ctx, fact),
    }
}

/// Facts that only have to be remembered.
fn note(ctx: &mut Context<'_>, fact: &EngineEvent) {
    match fact {
        EngineEvent::LoadingChanged {
            tab,
            loading,
            can_go_back,
            can_go_forward,
        } => with_page(ctx, *tab, |live| {
            if *loading && !live.page.loading {
                live.page.progress = 0.0;
            }
            live.page.loading = *loading;
            live.page.can_go_back = *can_go_back;
            live.page.can_go_forward = *can_go_forward;
        }),
        EngineEvent::Progress { tab, progress } => {
            with_page(ctx, *tab, |live| live.page.progress = *progress);
        }
        EngineEvent::RequestBlocked { tab, count } => {
            with_page(ctx, *tab, |live| live.page.blocked_requests = *count);
        }
        EngineEvent::LinkHovered { tab, url } => {
            with_page(ctx, *tab, |live| live.page.hovered_link.clone_from(url));
        }
        EngineEvent::TooltipChanged { tab, text } => {
            with_page(ctx, *tab, |live| live.tooltip.clone_from(text));
        }
        _ => {}
    }
}

fn with_page(ctx: &mut Context<'_>, tab: TabId, change: impl FnOnce(&mut LivePage)) {
    if let Some(live) = ctx.state.pages.get_mut(&tab) {
        change(live);
    }
}

fn titled(ctx: &mut Context<'_>, tab: TabId, title: &str) {
    with_page(ctx, tab, |live| title.clone_into(&mut live.title));
    tabs::tell_title(ctx.state, tab);
    let details = PageDetails {
        title: Some(title.to_owned()),
        favicon: None,
    };
    history::describe(ctx, tab, details);
}

fn illustrated(ctx: &mut Context<'_>, tab: TabId, icon: Option<&String>) {
    with_page(ctx, tab, |live| live.favicon = icon.cloned());
    tell_favicon(ctx, tab);
    if icon.is_some() {
        let details = PageDetails {
            title: None,
            favicon: icon.cloned(),
        };
        history::describe(ctx, tab, details);
    }
}

fn arrived(
    ctx: &mut Context<'_>,
    tab: TabId,
    url: &str,
    in_page: bool,
    security: ConnectionSecurity,
) {
    with_page(ctx, tab, |live| {
        if in_page {
            url.clone_into(&mut live.page.url);
        } else {
            begin_document(live, url);
        }
        live.page.security = security;
        if !live.page.is_blank() {
            live.arrival = Arrival::Done;
        }
    });
    if !in_page {
        close_menu(ctx, tab);
    }
    tell_address(ctx, tab);
    tell_favicon(ctx, tab);
    history::record(ctx, tab);
}

/// The row keeps its title until the page tells the new one, or ends loading without any. An icon
/// belongs to a site, and stays as long as the page does not leave it.
fn begin_document(live: &mut LivePage, url: &str) {
    if !same_site(&live.page.url, url) {
        live.favicon = None;
    }
    let progress = live.page.progress;
    live.page.begin_navigation(url);
    live.page.progress = progress;
    live.title.clear();
    live.tooltip = None;
}

fn failed(ctx: &mut Context<'_>, tab: TabId, error: PageError) {
    let is_elsewhere = ctx
        .state
        .workspace_with(tab)
        .and_then(|workspace| workspace.tab(tab))
        .is_some_and(|known| known.url != error.url);
    with_page(ctx, tab, |live| {
        begin_document(live, &error.url);
        live.page.loading = false;
        live.recorded = None;
        live.page.error = Some(error);
    });
    // A page that is only out of reach for now keeps its name.
    if is_elsewhere {
        tell_address(ctx, tab);
        tell_favicon(ctx, tab);
        tabs::tell_title(ctx.state, tab);
    }
}

fn crashed(ctx: &mut Context<'_>, tab: TabId) {
    let was_leaving = ctx.state.page(tab).is_some_and(|live| live.closing);
    if was_leaving || ctx.state.shown_in(tab).is_none() {
        // Nobody saw it fall, or will miss it: a tab that stays loads again when shown.
        tabs::closed(ctx, tab);
        return;
    }
    close_menu(ctx, tab);
    with_page(ctx, tab, |live| {
        let url = std::mem::take(&mut live.page.url);
        live.page.begin_navigation(url);
        live.page.loading = false;
        live.page.crashed = true;
    });
}

fn open_menu(ctx: &mut Context<'_>, tab: TabId, target: &ContextTarget) {
    let window = ctx.state.shown_in(tab);
    if let Some(window) = window.and_then(|window| ctx.state.windows.get_mut(&window)) {
        let target = target.clone();
        window.page_menu = Some(PageMenu { tab, target });
    }
}

fn tell_address(ctx: &mut Context<'_>, tab: TabId) {
    let Some(url) = ctx.state.page(tab).map(|live| live.page.url.clone()) else {
        return;
    };
    let known = ctx.state.workspace_with(tab).and_then(|all| all.tab(tab));
    if known.is_some_and(|known| known.url != url)
        && let Some(workspace) = tabs::workspace_of(ctx.state, tab)
    {
        // The tab was just found.
        let _ = workspace.set_url(tab, url);
    }
}

fn tell_favicon(ctx: &mut Context<'_>, tab: TabId) {
    let Some(icon) = ctx.state.page(tab).map(|live| live.favicon.clone()) else {
        return;
    };
    let known = ctx.state.workspace_with(tab).and_then(|all| all.tab(tab));
    if known.is_some_and(|known| known.favicon != icon)
        && let Some(workspace) = tabs::workspace_of(ctx.state, tab)
    {
        // The tab was just found.
        let _ = workspace.set_favicon(tab, icon);
    }
}
