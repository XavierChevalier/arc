//! What the user asks a page to do.

use super::{PageCommand, close_menu, fullscreen, links, paper};
use crate::core::Context;
use crate::features::tabs;
use crate::features::toasts::Message;
use crate::internal_page::InternalPage;
use crate::ports::engine::EngineRequest;
use crate::state::LivePage;
use solstice_domain::ids::TabId;
use solstice_domain::page::{DEFAULT_ZOOM, Disposition, zoom_in, zoom_out};

pub(crate) fn handle(ctx: &mut Context<'_>, tab: TabId, command: PageCommand) {
    close_menu(ctx, tab);
    match command {
        PageCommand::Navigate(url) => navigate(ctx, tab, &url),
        PageCommand::OpenLink { url, disposition } => {
            tabs::open_from(ctx, tab, &url, disposition);
        }
        PageCommand::SearchSelection(text) => search(ctx, tab, &text),
        PageCommand::Download(url) => links::download(ctx, tab, url),
        PageCommand::CopyText(text) => {
            ctx.copy(text);
            ctx.say(Message::TextCopied);
        }
        PageCommand::CloseMenu => {}
        // The rest is for a page that lives.
        _ if !ctx.state.pages.contains_key(&tab) => {}
        PageCommand::Back => ctx.engine(EngineRequest::Back { tab }),
        PageCommand::Forward => ctx.engine(EngineRequest::Forward { tab }),
        PageCommand::Reload { ignore_cache } => reload(ctx, tab, ignore_cache),
        PageCommand::Stop => ctx.engine(EngineRequest::Stop { tab }),
        PageCommand::ZoomIn => change(ctx, tab, |live| live.page.zoom = zoom_in(live.page.zoom)),
        PageCommand::ZoomOut => change(ctx, tab, |live| live.page.zoom = zoom_out(live.page.zoom)),
        PageCommand::ResetZoom => change(ctx, tab, |live| live.page.zoom = DEFAULT_ZOOM),
        PageCommand::ToggleMute => change(ctx, tab, |live| live.page.muted = !live.page.muted),
        PageCommand::TogglePlayback => toggle_playback(ctx, tab),
        PageCommand::Print => paper::print(ctx, tab),
        PageCommand::SavePdf => paper::ask_place(ctx, tab),
        PageCommand::ViewSource => ctx.engine(EngineRequest::ViewSource { tab }),
        PageCommand::ToggleDevTools => ctx.engine(EngineRequest::ToggleDevTools { tab }),
        PageCommand::Inspect(position) => ctx.engine(EngineRequest::Inspect { tab, position }),
        PageCommand::Edit(command) => ctx.engine(EngineRequest::Edit { tab, command }),
        PageCommand::ReplaceMisspelled(word) => {
            ctx.engine(EngineRequest::ReplaceMisspelled { tab, word });
        }
        PageCommand::ExitFullscreen => fullscreen::leave_page(ctx, tab),
    }
}

fn change(ctx: &mut Context<'_>, tab: TabId, change: impl FnOnce(&mut LivePage)) {
    if let Some(live) = ctx.state.pages.get_mut(&tab) {
        change(live);
    }
}

fn navigate(ctx: &mut Context<'_>, tab: TabId, url: &str) {
    let url = url.trim();
    if ctx.state.internal_page(tab).is_some() {
        // A page of the browser stays: what it leads to opens beside it.
        tabs::open(ctx, url, Disposition::NewTab);
    } else if tabs::admit(ctx, url, None, Some(tab)) {
        match InternalPage::parse(url) {
            Some(page) => {
                tabs::show_internal(ctx, page);
            }
            None => go(ctx, tab, url),
        }
    }
}

/// Sends a tab to an address already admitted. The tab keeps the address of the page it shows
/// until the new one arrives: a download, or a server that does not answer, changes nothing.
pub(crate) fn go(ctx: &mut Context<'_>, tab: TabId, url: &str) {
    let Some(live) = ctx.state.pages.get_mut(&tab) else {
        if let Some(workspace) = tabs::workspace_of(ctx.state, tab) {
            // The tab was just found.
            let _ = workspace.set_url(tab, url);
            tabs::load(ctx, tab);
            change(ctx, tab, |live| live.recorded = None);
        }
        return;
    };
    if live.page.is_blank() || live.page.is_broken() {
        live.page.begin_navigation(url);
    }
    live.page.loading = true;
    let url = url.to_owned();
    ctx.engine(EngineRequest::Navigate { tab, url });
}

fn reload(ctx: &mut Context<'_>, tab: TabId, ignore_cache: bool) {
    change(ctx, tab, |live| {
        if live.page.is_broken() {
            let url = std::mem::take(&mut live.page.url);
            live.page.begin_navigation(url);
        }
        live.page.loading = true;
    });
    ctx.engine(EngineRequest::Reload { tab, ignore_cache });
}

fn toggle_playback(ctx: &mut Context<'_>, tab: TabId) {
    change(ctx, tab, |live| {
        live.paused = live.page.media.as_ref().is_some_and(|media| media.playing);
    });
    ctx.engine(EngineRequest::TogglePlayback { tab });
}

fn search(ctx: &mut Context<'_>, tab: TabId, text: &str) {
    let text = text.trim();
    let engine = ctx.state.settings.default_engine();
    if let Some(url) = engine.map(|engine| engine.search_address(text)) {
        tabs::open_from(ctx, tab, &url, Disposition::NewTab);
    }
}
