//! Bringing a tab on screen, whether it exists or not.

use super::arranging::space_with_profile;
use crate::core::{Context, storage_kind};
use crate::features::toasts::{Message, Problem};
use crate::features::{browsing, preview, splits, windows};
use crate::internal_page::InternalPage;
use crate::ports::engine::StorageKind;
use crate::state::{LivePage, State, WindowKind};
use solstice_domain::ids::{ItemId, SpaceId, TabId};
use solstice_domain::page::Disposition;
use solstice_domain::web_address::{Frame, INTERNAL_SCHEME, NavigationVerdict, navigation_verdict};
use solstice_domain::workspace::{Container, Destination, Tab};

/// Start of the addresses the engine gives to the developer tools; the raw id of the inspected
/// tab follows.
const TOOLS: &str = "devtools://inspect/";
const SOURCE: &str = "view-source:";

/// Opens an address for the user or the browser itself. Returns the tab, when there is one.
pub(crate) fn open(ctx: &mut Context<'_>, url: &str, disposition: Disposition) -> Option<TabId> {
    let url = url.trim();
    let active = active_tab(ctx);
    if !admit(ctx, url, None, active) {
        return None;
    }
    match (InternalPage::parse(url), disposition) {
        (Some(page), Disposition::Current | Disposition::NewTab) => show_internal(ctx, page),
        _ => place(ctx, url, active, disposition),
    }
}

/// Opens an address a page leads to: a link, a script, or a tool about that page.
pub(crate) fn open_from(
    ctx: &mut Context<'_>,
    opener: TabId,
    url: &str,
    disposition: Disposition,
) -> Option<TabId> {
    let address = ctx.state.address(opener)?.to_owned();
    windows::stand_by(ctx, opener);
    if url.strip_prefix(TOOLS) == Some(opener.0.to_string().as_str()) {
        return open_tools(ctx, opener, url);
    }
    // Only the engine shows the source of a page, on demand; a page cannot ask for it.
    let is_source = url.strip_prefix(SOURCE) == Some(address.as_str());
    let from = (!is_source).then_some(address.as_str());
    if !admit(ctx, url, from, Some(opener)) {
        return None;
    }
    place(ctx, url, Some(opener), disposition)
}

/// Whether an address may be loaded. When it may not, tells the user or asks them.
pub(crate) fn admit(
    ctx: &mut Context<'_>,
    url: &str,
    from: Option<&str>,
    over: Option<TabId>,
) -> bool {
    match verdict(url, from) {
        NavigationVerdict::Load => true,
        NavigationVerdict::External => {
            browsing::offer_application(ctx, over, url);
            false
        }
        NavigationVerdict::Refuse => {
            ctx.say(Message::Problem(Problem::AddressRefused));
            false
        }
    }
}

fn verdict(url: &str, from: Option<&str>) -> NavigationVerdict {
    let is_ours = url
        .split_once(':')
        .is_some_and(|(scheme, _)| scheme.eq_ignore_ascii_case(INTERNAL_SCHEME));
    if is_ours && InternalPage::parse(url).is_none() {
        // The engine must never see one of our addresses, even a wrong one.
        return NavigationVerdict::Refuse;
    }
    navigation_verdict(url, from, Frame::Main)
}

fn place(
    ctx: &mut Context<'_>,
    url: &str,
    opener: Option<TabId>,
    disposition: Disposition,
) -> Option<TabId> {
    use Disposition as D;
    let is_web = InternalPage::parse(url).is_none();
    let is_private = kind(ctx) == Some(WindowKind::Private);
    match disposition {
        D::Current | D::NewTab | D::BackgroundTab | D::MiniWindow
            if is_web && preview::is_waiting(ctx) =>
        {
            preview::fill(ctx, url)
        }
        D::Current => open_here(ctx, url, opener),
        D::BackgroundTab => open_behind(ctx, url, opener),
        D::Preview if is_web && preview::fits(ctx, opener) => preview::open(ctx, url),
        // A mini window belongs to the ordinary profiles: a private page must not leave its own.
        D::MiniWindow if is_web && !is_private => preview::open_mini(ctx, url, opener),
        D::NewTab | D::Preview | D::MiniWindow => open_tab(ctx, url, opener),
        D::NewWindow => {
            let kind = if is_private {
                WindowKind::Private
            } else {
                WindowKind::Main
            };
            let space = space_for(ctx, opener);
            windows::open(ctx, kind);
            if let (Some(window), Some(space)) = (ctx.window_mut(), space) {
                window.space = space;
            }
            open_tab(ctx, url, None)
        }
        D::Split => splits::open_beside(ctx, url, opener),
    }
}

/// In the active tab, unless it shows a page of the browser: that one stays.
fn open_here(ctx: &mut Context<'_>, url: &str, opener: Option<TabId>) -> Option<TabId> {
    let active = active_tab(ctx).filter(|tab| ctx.state.internal_page(*tab).is_none());
    let Some(tab) = active else {
        return open_tab(ctx, url, opener);
    };
    browsing::go(ctx, tab, url);
    Some(tab)
}

/// At the top of the day, and on screen.
pub(crate) fn open_tab(ctx: &mut Context<'_>, url: &str, opener: Option<TabId>) -> Option<TabId> {
    let space = space_for(ctx, opener)?;
    windows::enter(ctx);
    let tab = insert(ctx, url, space, 0)?;
    activate_tab(ctx, tab);
    Some(tab)
}

/// Just after its opener, without showing it.
fn open_behind(ctx: &mut Context<'_>, url: &str, opener: Option<TabId>) -> Option<TabId> {
    let space = space_for(ctx, opener)?;
    let workspace = ctx.workspace();
    let row = opener.and_then(|opener| workspace.locate(workspace.row_of(opener)));
    let index = row
        .filter(|row| row.container == Container::Today(space))
        .map_or(0, |row| row.index + 1);
    insert(ctx, url, space, index)
}

/// Adds a tab to the day of a space and loads it.
pub(crate) fn insert(
    ctx: &mut Context<'_>,
    url: &str,
    space: SpaceId,
    index: usize,
) -> Option<TabId> {
    let tab: TabId = ctx.state.ids.allocate();
    let new = Tab::new(tab, url, ctx.now);
    let destination = Destination::Today { space, index };
    if let Err(error) = ctx.workspace_mut().insert_tab(new, destination) {
        ctx.explain(&error);
        return None;
    }
    load(ctx, tab);
    Some(tab)
}

/// The space where what `opener` opens goes: its own, so that the pages share their storage. The
/// current one when nothing says otherwise.
pub(crate) fn space_for(ctx: &Context<'_>, opener: Option<TabId>) -> Option<SpaceId> {
    let workspace = ctx.workspace();
    let current = ctx.window().map(|window| window.space);
    opener
        .and_then(|opener| workspace.locate(opener))
        .and_then(|location| {
            let of_profile = || space_with_profile(workspace, location.profile, current);
            location.space.or_else(of_profile)
        })
        .or(current)
        .or_else(|| workspace.spaces().first().map(|space| space.id))
}

/// Next to the page they inspect, or in a window of their own when that page has no neighbours.
/// A page has only one of them: when they are open, they come back on screen.
fn open_tools(ctx: &mut Context<'_>, opener: TabId, url: &str) -> Option<TabId> {
    if let Some(tools) = tab_at(ctx, url) {
        windows::stand_by(ctx, tools);
        windows::raise(ctx);
        activate_tab(ctx, tools);
        return Some(tools);
    }
    if splits::has_room(ctx, opener) {
        splits::open_beside(ctx, url, Some(opener))
    } else if kind(ctx) == Some(WindowKind::Private) {
        open_tab(ctx, url, Some(opener))
    } else {
        preview::open_mini(ctx, url, Some(opener))
    }
}

/// The tab of an address, be it without a live page, or in a window that has no sidebar.
fn tab_at(ctx: &Context<'_>, url: &str) -> Option<TabId> {
    let known = ctx.workspace().tabs().find(|tab| tab.url == url);
    let mut live = ctx.state.pages.iter();
    known.map(|tab| tab.id).or_else(|| {
        let there = live.find(|(_, live)| live.page.url == url);
        there.map(|(tab, _)| *tab)
    })
}

/// The developer tools live as long as the page they inspect: they are not worth remembering.
pub(crate) fn is_tools(url: &str) -> bool {
    url.starts_with(TOOLS)
}

/// Shows a page of the browser, in the tab that already has it if there is one.
pub(crate) fn show_internal(ctx: &mut Context<'_>, page: InternalPage) -> Option<TabId> {
    windows::enter(ctx);
    let url = page.url();
    let same_place = ctx.workspace().tabs().find_map(|tab| {
        InternalPage::parse(&tab.url)
            .is_some_and(|shown| shown.is_same_place(page))
            .then(|| (tab.id, tab.url == url))
    });
    let Some((tab, is_there)) = same_place else {
        return open_tab(ctx, &url, None);
    };
    if !is_there {
        // The tab exists: it was just found.
        let _ = ctx.workspace_mut().set_url(tab, url);
    }
    activate_tab(ctx, tab);
    Some(tab)
}

/// Shows a row of the sidebar. A split comes back with the pane used last.
pub(crate) fn activate(ctx: &mut Context<'_>, item: ItemId) {
    if matches!(item, ItemId::Folder(_)) {
        return;
    }
    let panes = ctx.workspace().tabs_in(item);
    let recent = ctx.window().map(|window| window.recent.clone());
    let last_used = recent.into_iter().flatten().find(|tab| panes.contains(tab));
    if let Some(tab) = last_used.or_else(|| panes.first().copied()) {
        activate_tab(ctx, tab);
    }
}

/// Shows a tab in the current window, in its own space. It loads if it was not.
pub(crate) fn activate_tab(ctx: &mut Context<'_>, tab: TabId) {
    let Some(location) = ctx.workspace().locate(tab) else {
        return;
    };
    windows::enter(ctx);
    let workspace = ctx.workspace();
    let current = ctx.window().map(|window| window.space);
    // A favourite belongs to every space of its profile: the window stays where it is if it can.
    let space = location
        .space
        .or_else(|| space_with_profile(workspace, location.profile, current));
    if let (Some(window), Some(space)) = (ctx.window_mut(), space) {
        window.space = space;
        window.active.insert(space, tab);
    }
}

/// Gives a tab its live page, unless it has one or is a page of the browser.
pub(crate) fn load(ctx: &mut Context<'_>, tab: TabId) {
    let known = ctx
        .state
        .workspace_with(tab)
        .and_then(|workspace| workspace.tab(tab));
    let (Some(known), Some(storage)) = (known, storage_of(ctx.state, tab)) else {
        return;
    };
    if ctx.state.pages.contains_key(&tab) || !is_loadable(&known.url) {
        return;
    }
    let mut page = LivePage::new(tab, known.url.clone(), storage, ctx.now);
    page.page.loading = true;
    page.title.clone_from(&known.title);
    page.favicon.clone_from(&known.favicon);
    if !known.title.is_empty() {
        // The page was read before: loading it again is not another visit.
        page.recorded = browsing::recordable(&known.url);
    }
    ctx.state.pages.insert(tab, page);
}

/// Addresses of saved, imported or received tabs were never checked.
fn is_loadable(url: &str) -> bool {
    let is_ours = InternalPage::parse(url).is_some();
    !is_ours && (is_tools(url) || verdict(url, None) == NavigationVerdict::Load)
}

/// The storage a tab of the sidebar uses: the one of its profile.
fn storage_of(state: &State, tab: TabId) -> Option<StorageKind> {
    let is_private = state
        .private
        .as_ref()
        .is_some_and(|private| private.tab(tab).is_some());
    let kind = if is_private {
        WindowKind::Private
    } else {
        WindowKind::Main
    };
    let location = state.workspace_with(tab)?.locate(tab)?;
    Some(storage_kind(kind, location.profile))
}

/// The storage of a page that will belong to the current window rather than to a space.
pub(crate) fn storage_here(ctx: &Context<'_>) -> Option<StorageKind> {
    let window = ctx.window()?;
    let profile = ctx.state.active_profile(window)?;
    Some(storage_kind(window.kind, profile))
}

fn active_tab(ctx: &Context<'_>) -> Option<TabId> {
    ctx.state.active_tab(ctx.window()?)
}

fn kind(ctx: &Context<'_>) -> Option<WindowKind> {
    ctx.window().map(|window| window.kind)
}
