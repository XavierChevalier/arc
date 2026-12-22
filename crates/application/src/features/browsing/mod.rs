//! What happens inside a page: moving through addresses, zoom, sound, printing, context menu.
//! Also records what the engine reports about pages.

mod commands;
mod facts;
mod fullscreen;
mod history;
mod links;
mod paper;
mod zoom;

pub(crate) use commands::{go, handle};
pub(crate) use facts::on_engine;
pub(crate) use fullscreen::leave as leave_fullscreen;
pub(crate) use history::recordable;
pub(crate) use links::offer_application;
pub(crate) use paper::on_pdf_place;
pub(crate) use zoom::worth_saving as zooms_worth_saving;

use crate::core::Context;
use crate::ports::engine::{ContextTarget, EditCommand};
use solstice_domain::geometry::Point;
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
    /// Shows in the developer tools what is at a place of the page.
    Inspect(Point),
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

/// The menu of a page goes with what it was about.
fn close_menu(ctx: &mut Context<'_>, tab: TabId) {
    for window in ctx.state.windows.values_mut() {
        window.page_menu.take_if(|menu| menu.tab == tab);
    }
}
