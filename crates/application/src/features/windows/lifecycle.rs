//! Opening and closing windows.

use super::WindowCommand;
use super::leaving::{End, leave};
use crate::core::Context;
use crate::features::tabs::{self, Farewell};
use crate::ports::vocabulary::Text;
use crate::state::{Question, SavedWindow, Session, State, Window, WindowKind};
use solstice_domain::ids::{SpaceId, TabId, WindowId};
use solstice_domain::library::DownloadStatus;
use solstice_domain::shortcuts::Platform;
use solstice_domain::workspace::Workspace;
use std::collections::BTreeMap;

/// Opens an empty window and makes it the current one.
pub(crate) fn open(ctx: &mut Context<'_>, kind: WindowKind) -> WindowId {
    if kind == WindowKind::Private && ctx.state.private.is_none() {
        let name = ctx.text(&Text::PrivateSpace);
        ctx.state.private = Some(Workspace::new_private(&mut ctx.state.ids, &name));
    }
    let id = ctx.state.ids.allocate();
    let mut window = Window::new(id, kind, first_space(ctx, kind));
    if let Some(model) = model_for(ctx, kind) {
        window.space = model.space;
        window.sidebar.docked = model.sidebar.docked;
        window.sidebar.width = model.sidebar.width;
    }
    add(ctx, window);
    id
}

/// The window a new one looks like: the last that shows the same tabs.
fn model_for<'a>(ctx: &'a Context<'_>, kind: WindowKind) -> Option<&'a Window> {
    let is_private = |kind: WindowKind| kind == WindowKind::Private;
    let used = ctx
        .state
        .focus_order
        .iter()
        .filter_map(|id| ctx.state.window(*id));
    ctx.window()
        .into_iter()
        .chain(used)
        .find(|window| is_private(window.kind) == is_private(kind))
}

/// Opens the windows of the last session, or a first one.
pub(crate) fn restore(ctx: &mut Context<'_>, session: &Session) {
    let inspected = forget_tools(ctx);
    let saved: &[SavedWindow] = if ctx.state.settings.restore_session {
        &session.windows
    } else {
        &[]
    };
    // The window used last comes first in the session, and must be opened last.
    for saved in saved.iter().rev() {
        let id = ctx.state.ids.allocate();
        let known = ctx.state.workspace.space(saved.space).map(|space| space.id);
        let space = known.unwrap_or_else(|| first_space(ctx, WindowKind::Main));
        let mut window = Window::new(id, WindowKind::Main, space);
        window.active.clone_from(&saved.active);
        for tab in window.active.values_mut() {
            *tab = inspected.get(tab).copied().unwrap_or(*tab);
        }
        window.sidebar.docked = saved.sidebar_docked;
        window.sidebar.width = saved.sidebar_width;
        window.placement = saved.placement;
        add(ctx, window);
    }
    if ctx.state.windows.is_empty() {
        open(ctx, WindowKind::Main);
    }
}

/// Developer tools left open have no page to inspect any more. Tells which tab was beside each.
fn forget_tools(ctx: &mut Context<'_>) -> BTreeMap<TabId, TabId> {
    let workspace = &ctx.state.workspace;
    let tools: Vec<TabId> = workspace
        .tabs()
        .filter(|tab| tabs::is_tools(&tab.url))
        .map(|tab| tab.id)
        .collect();
    let beside = |tools: &TabId| {
        let split = workspace.split_of(*tools)?;
        let other = split.panes.iter().find(|pane| *pane != tools)?;
        Some((*tools, *other))
    };
    let inspected = tools.iter().filter_map(beside).collect();
    for tab in tools {
        // It was just found.
        let _ = ctx.state.workspace.remove(tab);
    }
    inspected
}

/// Closes a window. The page of a mini window may object; the tabs of the others stay. The last
/// window takes every page along, and waits until they agree.
pub(super) fn close(ctx: &mut Context<'_>, id: WindowId) {
    let Some(window) = ctx.state.window(id) else {
        return;
    };
    let mini_tab = window.mini_tab;
    if ctx.state.windows.len() == 1 {
        ctx.window = id;
        end_with_it(ctx);
        return;
    }
    match mini_tab {
        // The window follows its page.
        Some(tab) => tabs::ask_to_close(ctx, tab, Farewell::Close),
        None => remove(ctx.state, id),
    }
}

/// The current window is the last one, or was. Every page leaves with it, wherever it is.
pub(super) fn end_with_it(ctx: &mut Context<'_>) {
    let last = Some(ctx.window);
    if !ends_with_its_windows(ctx.state) {
        leave(ctx, End::LastWindow, last);
    } else if running_downloads(ctx.state) > 0 {
        quit(ctx);
    } else {
        leave(ctx, End::Browser, last);
    }
}

pub(super) fn remove(state: &mut State, id: WindowId) {
    state.windows.remove(&id);
    state.focus_order.retain(|other| *other != id);
}

/// Ends the browser, unless files are still coming and the user would rather wait, or a page has
/// something to lose.
pub(super) fn quit(ctx: &mut Context<'_>) {
    let count = running_downloads(ctx.state);
    if count == 0 {
        leave(ctx, End::Browser, None);
        return;
    }
    if ctx.window().is_none() {
        open(ctx, WindowKind::Main);
    }
    let question = Question::QuitDuringDownloads { count };
    ctx.confirm(question, WindowCommand::QuitNow);
}

/// On macOS an application outlives its windows; elsewhere nobody could reach it any more.
fn ends_with_its_windows(state: &State) -> bool {
    state.environment.platform != Platform::MacOs
}

fn running_downloads(state: &State) -> usize {
    state
        .downloads
        .iter()
        .filter(|download| download.status == DownloadStatus::InProgress)
        .count()
}

fn add(ctx: &mut Context<'_>, window: Window) {
    let id = window.id;
    ctx.state.windows.insert(id, window);
    ctx.state.focus_order.insert(0, id);
    ctx.window = id;
}

pub(super) fn first_space(ctx: &Context<'_>, kind: WindowKind) -> SpaceId {
    let workspace = match (&ctx.state.private, kind) {
        (Some(private), WindowKind::Private) => private,
        _ => &*ctx.state.workspace,
    };
    // A workspace always has a space.
    workspace
        .spaces()
        .first()
        .map_or(SpaceId(0), |space| space.id)
}
