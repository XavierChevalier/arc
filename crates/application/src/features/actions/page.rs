//! The page looked at, and what plays in the others.

use super::situation::Situation;
use crate::command::Command;
use crate::features::browsing::PageCommand;
use crate::features::capture::CaptureCommand;
use crate::features::find::FindCommand;
use crate::features::media::MiniPlayerCommand;
use crate::features::tabs;
use crate::features::tweaks::TweakCommand;
use solstice_domain::ids::{TabId, TweakId};
use solstice_domain::page::{MAX_ZOOM, MIN_ZOOM, Page, is_zoomed};
use solstice_domain::shortcuts::ids;
use solstice_domain::tweaks::Tweak;
use solstice_domain::web_address::host_of;

pub(super) fn command(here: &Situation<'_>, id: &str) -> Option<Command> {
    media(here, id)
        .or_else(|| tweak(here, id))
        .or_else(|| here.document().and_then(|page| on_document(page, id)))
        .or_else(|| {
            let page = here.page()?;
            let zoom = here.state.zoom(page.tab);
            Some(Command::Page(page.tab, on_page(page, zoom, id)?))
        })
}

fn on_page(page: &Page, zoom: f64, id: &str) -> Option<PageCommand> {
    let (command, makes_sense) = match id {
        ids::BACK => (PageCommand::Back, page.can_go_back),
        ids::FORWARD => (PageCommand::Forward, page.can_go_forward),
        ids::RELOAD => (reload(false), true),
        ids::HARD_RELOAD => (reload(true), true),
        ids::STOP => (PageCommand::Stop, page.loading),
        ids::ZOOM_IN => (PageCommand::ZoomIn, zoom < MAX_ZOOM),
        ids::ZOOM_OUT => (PageCommand::ZoomOut, zoom > MIN_ZOOM),
        ids::ZOOM_RESET => (PageCommand::ResetZoom, is_zoomed(zoom)),
        ids::DEVELOPER_TOOLS => (PageCommand::ToggleDevTools, true),
        ids::TOGGLE_MUTE => (PageCommand::ToggleMute, true),
        _ => return None,
    };
    makes_sense.then_some(command)
}

const fn reload(ignore_cache: bool) -> PageCommand {
    PageCommand::Reload { ignore_cache }
}

fn on_document(page: &Page, id: &str) -> Option<Command> {
    let on_page = |command| Some(Command::Page(page.tab, command));
    let is_searched = page.find.as_ref().is_some_and(|it| !it.query.is_empty());
    match id {
        ids::PRINT => on_page(PageCommand::Print),
        ids::SAVE_PDF => on_page(PageCommand::SavePdf),
        ids::VIEW_SOURCE => on_page(PageCommand::ViewSource),
        ids::CAPTURE => Some(CaptureCommand::Start.into()),
        ids::CAPTURE_FULL_PAGE => Some(CaptureCommand::TakeFullPage.into()),
        ids::FIND => Some(FindCommand::Open.into()),
        ids::FIND_NEXT => is_searched.then(|| FindCommand::Next.into()),
        ids::FIND_PREVIOUS => is_searched.then(|| FindCommand::Previous.into()),
        _ => None,
    }
}

/// Music goes on in the background: what plays may be in another tab.
fn media(here: &Situation<'_>, id: &str) -> Option<Command> {
    let player = here.state.mini_player;
    match id {
        ids::TOGGLE_PLAYBACK => {
            let seen = here.page().filter(|page| page.media.is_some());
            let tab = seen
                .map(|page| page.tab)
                .or_else(|| player.map(|player| player.tab))
                .or_else(|| playing(here))?;
            Some(Command::Page(tab, PageCommand::TogglePlayback))
        }
        ids::MINI_PLAYER if player.is_some() => Some(MiniPlayerCommand::Return.into()),
        ids::MINI_PLAYER if here.has_sidebar() => {
            let tab = film_on_screen(here).or_else(|| film_elsewhere(here))?;
            Some(MiniPlayerCommand::Show(tab).into())
        }
        _ => None,
    }
}

fn playing(here: &Situation<'_>) -> Option<TabId> {
    let mut pages = here.state.pages.values().map(|live| &live.page);
    pages.find(|page| plays(page)).map(|page| page.tab)
}

/// The film goes to the corner when another tab can take its place.
fn film_on_screen(here: &Situation<'_>) -> Option<TabId> {
    let tab = here.tab.filter(|_| here.window.preview.is_none())?;
    let has_film = has_video(&here.state.page(tab)?.page);
    (has_film && tabs::used_before(here.state, here.window).is_some()).then_some(tab)
}

/// Private tabs are not to be seen from the other windows.
fn film_elsewhere(here: &Situation<'_>) -> Option<TabId> {
    let is_hidden = |tab| here.workspace.tab(tab).is_some() && here.state.shown_in(tab).is_none();
    let mut pages = here.state.pages.values().map(|live| &live.page);
    let film = pages.find(|page| plays(page) && has_video(page) && is_hidden(page.tab));
    film.map(|page| page.tab)
}

fn plays(page: &Page) -> bool {
    page.media.as_ref().is_some_and(|media| media.playing)
}

fn has_video(page: &Page) -> bool {
    page.media.as_ref().is_some_and(|media| media.has_video)
}

/// The editor stands beside a tab: there is no room for it in a mini window or a preview.
fn tweak(here: &Situation<'_>, id: &str) -> Option<Command> {
    let tab = here
        .tab
        .filter(|_| here.has_sidebar() && here.window.preview.is_none())?;
    let url = here.address().filter(|url| url.starts_with("http"))?;
    match id {
        ids::NEW_TWEAK => Some(TweakCommand::Edit(tab).into()),
        ids::TOGGLE_TWEAK => {
            let tweak = tweak_of(&here.state.tweaks, &host_of(url)?)?;
            Some(TweakCommand::Toggle(tweak).into())
        }
        _ => None,
    }
}

/// The tweak made for a host, on or off; the closest one when several cover it.
fn tweak_of(tweaks: &[Tweak], host: &str) -> Option<TweakId> {
    let covering = tweaks.iter().filter(|tweak| tweak.covers(host));
    let closest = covering.max_by_key(|tweak| (tweak.host.len(), tweak.id));
    closest.map(|tweak| tweak.id)
}
