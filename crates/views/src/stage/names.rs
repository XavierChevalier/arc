//! How a tab is called and pictured, whether it is in a space or not.

use crate::Element;
use crate::images::ImageKey;
use crate::sidebar::face::initial_tile;
use crate::view::View;
use solstice_application::internal_page::InternalPage;
use solstice_domain::ids::TabId;
use solstice_domain::web_address::{brief_address, display_host, host_of};
use solstice_ui::prelude::*;
use std::borrow::Cow;

/// The title of a tab, or its address while it has none.
pub(crate) fn title_of(view: &View<'_>, tab: TabId) -> String {
    let address = || brief_address(view.state.address(tab).unwrap_or_default()).into_owned();
    given_title(view, tab).unwrap_or_else(address)
}

/// Whether the name of a tab is more than its address.
pub(crate) fn is_titled(view: &View<'_>, tab: TabId) -> bool {
    given_title(view, tab).is_some()
}

fn given_title(view: &View<'_>, tab: TabId) -> Option<String> {
    let address = view.state.address(tab).unwrap_or_default();
    let known = view.state.workspace_with(tab);
    let known = known.and_then(|workspace| workspace.display_title(tab));
    let live = view.state.page(tab).map(|page| page.title.as_str().into());
    let mut titles = known.into_iter().chain(live);
    let written = |title: &Cow<'_, str>| {
        let is_address = *title == address || *title == brief_address(address);
        !title.trim().is_empty() && !is_address
    };
    titles.find(written).map(Cow::into_owned)
}

/// The site a tab is on, for a sentence. `None` for an address without a host.
pub(crate) fn site_of(view: &View<'_>, tab: TabId) -> Option<String> {
    host_in(view.state.address(tab)?)
}

/// The host of an address or of an origin, for a sentence.
pub(crate) fn host_in(address: &str) -> Option<String> {
    Some(shortened(&display_host(&host_of(address)?)))
}

/// Letters of a host in a sentence, which must not run out of the few lines it has.
const LETTERS: usize = 80;

/// A name of a site is read from its end: whoever owns `evil.example` can put
/// `accounts.bank.example.` and two hundred letters before it.
pub(crate) fn shortened(host: &str) -> String {
    match host.char_indices().nth_back(LETTERS) {
        Some((start, first)) => format!("…{}", &host[start + first.len_utf8()..]),
        None => host.to_owned(),
    }
}

/// The icon of the site a tab shows.
pub(crate) fn favicon(view: &View<'_>, tab: TabId, side: f32) -> Element {
    let live = view.state.page(tab).and_then(|page| page.favicon.clone());
    let stored = || {
        let workspace = view.state.workspace_with(tab)?;
        workspace.tab(tab)?.favicon.clone()
    };
    let known = live.or_else(stored).map(ImageKey::Favicon);
    let image = known.and_then(|key| view.images.picture(&key));
    let element = match image {
        Some(image) => picture(image.texture).radius(side * 0.22).clip(),
        None => stand_in(view, tab, side),
    };
    element.square(side).shrink(0.0).decorative()
}

/// The picture of a page of the browser, or of a site that has none.
fn stand_in(view: &View<'_>, tab: TabId, side: f32) -> Element {
    let name = match view.state.internal_page(tab) {
        Some(InternalPage::Welcome) => "sun",
        Some(InternalPage::Settings(_)) => "settings",
        Some(InternalPage::Library(_)) => "library",
        Some(InternalPage::Board(_)) => "board",
        Some(InternalPage::Note(_)) => "note",
        None => {
            let address = view.state.address(tab).unwrap_or_default();
            let tile = initial_tile(view.tokens(), address, side);
            return tile.unwrap_or_else(|| muted_icon(view, "globe"));
        }
    };
    muted_icon(view, name)
}

fn muted_icon(view: &View<'_>, name: &'static str) -> Element {
    icon(name).color(view.tokens().colors.text_muted)
}
