//! Bringing a tab on screen, whether it exists or not.

use crate::core::{Context, storage_kind};
use crate::features::toasts::{Message, Problem};
use crate::internal_page::InternalPage;
use crate::state::{LivePage, WindowKind};
use solstice_domain::ids::{ItemId, TabId};
use solstice_domain::page::Disposition;
use solstice_domain::web_address::{Frame, NavigationVerdict, navigation_verdict};
use solstice_domain::workspace::{Destination, Tab};

/// Opens an address for the user or the browser itself. Returns the tab, when there is one.
pub(crate) fn open(ctx: &mut Context<'_>, url: &str, disposition: Disposition) -> Option<TabId> {
    if InternalPage::parse(url).is_none()
        && navigation_verdict(url, None, Frame::Main) != NavigationVerdict::Load
    {
        ctx.say(Message::Problem(Problem::AddressRefused));
        return None;
    }
    let space = ctx.window()?.space;
    let tab: TabId = ctx.state.ids.allocate();
    let now = ctx.now;
    let destination = Destination::Today { space, index: 0 };
    if let Err(error) = ctx
        .workspace_mut()
        .insert_tab(Tab::new(tab, url, now), destination)
    {
        ctx.explain(&error);
        return None;
    }
    load(ctx, tab);
    if disposition != Disposition::BackgroundTab {
        activate_tab(ctx, tab);
    }
    Some(tab)
}

/// Shows a page of the browser, in the tab that already has it if there is one.
pub(crate) fn show_internal(ctx: &mut Context<'_>, page: InternalPage) -> Option<TabId> {
    let same_place = ctx.workspace().tabs().find_map(|tab| {
        InternalPage::parse(&tab.url)
            .is_some_and(|shown| shown.is_same_place(page))
            .then_some(tab.id)
    });
    let Some(tab) = same_place else {
        return open(ctx, &page.url(), Disposition::NewTab);
    };
    // The tab exists: it was just found.
    let _ = ctx.workspace_mut().set_url(tab, page.url());
    activate_tab(ctx, tab);
    Some(tab)
}

/// Shows a row of the sidebar. A split comes back with the pane used last.
pub(crate) fn activate(ctx: &mut Context<'_>, item: ItemId) {
    let panes = ctx.workspace().tabs_in(item);
    let recent = ctx.window().map(|window| window.recent.clone());
    let last_used = recent.into_iter().flatten().find(|tab| panes.contains(tab));
    let is_folder = matches!(item, ItemId::Folder(_));
    if let Some(tab) = last_used
        .or_else(|| panes.first().copied())
        .filter(|_| !is_folder)
    {
        activate_tab(ctx, tab);
    }
}

/// Shows a tab in the current window, in its own space, and loads what is not loaded.
pub(crate) fn activate_tab(ctx: &mut Context<'_>, tab: TabId) {
    let Some(location) = ctx.workspace().locate(tab) else {
        return;
    };
    let now = ctx.now;
    let Some(window) = ctx.window_mut() else {
        return;
    };
    // A favourite belongs to every space of its profile: the window stays where it is.
    if let Some(space) = location.space {
        window.space = space;
    }
    window.active.insert(window.space, tab);
    window.recent.retain(|other| *other != tab);
    window.recent.insert(0, tab);
    window.covering_tab = None;
    window.page_menu = None;
    for pane in ctx.workspace().tabs_in(ctx.workspace().row_of(tab)) {
        load(ctx, pane);
    }
    // The tab was located above.
    let _ = ctx.workspace_mut().touch(tab, now);
}

/// Gives a tab its live page, unless it has one or is a page of the browser.
pub(crate) fn load(ctx: &mut Context<'_>, tab: TabId) {
    let workspace = ctx.workspace();
    let (Some(known), Some(location)) = (workspace.tab(tab), workspace.locate(tab)) else {
        return;
    };
    if ctx.state.pages.contains_key(&tab) || InternalPage::parse(&known.url).is_some() {
        return;
    }
    let kind = ctx.window().map_or(WindowKind::Main, |window| window.kind);
    let mut page = LivePage::new(
        tab,
        known.url.clone(),
        storage_kind(kind, location.profile),
        ctx.now,
    );
    page.title.clone_from(&known.title);
    page.favicon.clone_from(&known.favicon);
    ctx.state.pages.insert(tab, page);
}
