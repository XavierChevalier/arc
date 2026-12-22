//! What happens inside a page: moving through addresses, zoom, sound, printing, context menu.
//! Also records what the engine reports about pages.

use crate::core::Context;
use crate::ports::engine::EngineEvent;
use crate::ports::engine::{ContextTarget, EditCommand};
use crate::reply::Reply;
use solstice_domain::ids::TabId;
use solstice_domain::page::Disposition;

/// Always about one page.
#[derive(Clone, Debug, PartialEq)]
pub enum PageCommand {
    Navigate(String),
    Back,
    Forward,
    Reload {
        ignore_cache: bool,
    },
    Stop,
    ZoomIn,
    ZoomOut,
    ResetZoom,
    ToggleMute,
    TogglePlayback,
    Print,
    SavePdf,
    ViewSource,
    ToggleDevTools,
    Edit(EditCommand),
    ReplaceMisspelled(String),
    /// Follows a link chosen from a menu.
    OpenLink {
        url: String,
        disposition: Disposition,
    },
    SearchSelection(String),
    Download(String),
    CopyText(String),
    ExitFullscreen,
    CloseMenu,
}

/// The menu of a page, open under the pointer.
#[derive(Clone, Debug, PartialEq)]
pub struct PageMenu {
    pub tab: TabId,
    pub target: ContextTarget,
}

pub(crate) fn handle(ctx: &mut Context<'_>, tab: TabId, command: PageCommand) {
    let _ = (ctx, tab, command);
}

pub(crate) fn on_engine(ctx: &mut Context<'_>, fact: &EngineEvent) {
    let _ = (ctx, fact);
}

pub(crate) fn on_pdf_place(ctx: &mut Context<'_>, tab: TabId, reply: Reply) {
    let _ = (ctx, tab, reply);
}
