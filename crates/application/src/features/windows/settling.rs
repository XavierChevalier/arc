//! Puts order after an event, whichever feature handled it: windows show tabs that exist, live
//! pages belong to somebody, and what depends on a tab leaves with it.

use super::lifecycle::{self, ends_with_its_windows, first_space};
use super::succession::{Glimpse, succeed};
use crate::core::{Context, storage_kind};
use crate::features::{browsing, media, tabs};
use crate::state::{LivePage, State, Window, WindowKind};
use solstice_domain::ids::{TabId, WindowId};
use std::collections::{BTreeMap, BTreeSet};

/// What was there before an event.
#[derive(Debug)]
pub(crate) struct Before {
    windows: BTreeMap<WindowId, Glimpse>,
    workspace: u64,
    tidy_titles: bool,
}

impl Before {
    pub(crate) fn new(state: &State) -> Self {
        let windows = state.windows.values();
        Self {
            windows: windows
                .map(|window| (window.id, Glimpse::of(state, window)))
                .collect(),
            workspace: state.workspace.revision(),
            tidy_titles: state.settings.tidy_tab_titles,
        }
    }

    pub(crate) fn settle(self, ctx: &mut Context<'_>) {
        close_empty_windows(ctx.state);
        forget_private_tabs(ctx.state);
        if ctx.state.windows.is_empty() {
            if !self.windows.is_empty() && ends_with_its_windows(ctx.state) {
                lifecycle::quit(ctx);
            }
            if ctx.state.windows.is_empty() {
                // Nothing may play or work behind the back of the user.
                ctx.state.pages.clear();
            }
        }
        let windows: Vec<_> = ctx.state.windows.keys().copied().collect();
        for id in windows {
            settle_window(ctx, id, self.windows.get(&id));
        }
        if ctx.state.workspace.revision() != self.workspace {
            change_storage(ctx);
        }
        drop_orphans(ctx.state);
        self.follow_the_screen(ctx);
        if ctx.state.settings.tidy_tab_titles != self.tidy_titles {
            tabs::tell_all(ctx.state);
        }
        tabs::name_internal_pages(ctx);
    }

    /// The time a tab was last seen decides when it leaves the sidebar.
    fn follow_the_screen(&self, ctx: &mut Context<'_>) {
        let seen: Vec<(TabId, WindowId)> = self
            .windows
            .iter()
            .flat_map(|(id, before)| before.panes.iter().map(|tab| (*tab, *id)))
            .collect();
        let was_seen = |tab: &TabId| seen.iter().any(|(other, _)| other == tab);
        let is_seen = |tab: &TabId| ctx.state.shown_in(*tab).is_some();
        let left: Vec<_> = seen
            .iter()
            .filter(|(tab, _)| !is_seen(tab))
            .copied()
            .collect();
        let windows = ctx.state.windows.values();
        let shown = windows.flat_map(|window| ctx.state.active_panes(window));
        let arrived: Vec<_> = shown.filter(|tab| !was_seen(tab)).collect();
        for tab in left.iter().map(|(tab, _)| *tab).chain(arrived) {
            touch(ctx, tab);
        }
        media::follow(ctx, &left);
    }
}

fn touch(ctx: &mut Context<'_>, tab: TabId) {
    let known = ctx.state.workspace_with(tab).and_then(|all| all.tab(tab));
    if known.is_some_and(|known| known.last_active_at < ctx.now)
        && let Some(workspace) = tabs::workspace_of(ctx.state, tab)
    {
        // The tab was just found.
        let _ = workspace.touch(tab, ctx.now);
    }
}

/// A mini window has a page, or a question about which one to open.
fn close_empty_windows(state: &mut State) {
    let mut empty = Vec::new();
    for window in state.windows.values_mut() {
        let is_gone = |tab: &mut TabId| !state.pages.contains_key(tab);
        window.mini_tab.take_if(is_gone);
        let is_empty = window.mini_tab.is_none() && window.overlay.is_none();
        if window.kind == WindowKind::Mini && is_empty {
            empty.push(window.id);
        }
    }
    for window in empty {
        lifecycle::remove(state, window);
    }
}

/// The storage of private pages is in memory, and goes with the last of them.
fn forget_private_tabs(state: &mut State) {
    let is_private = |window: &Window| window.kind == WindowKind::Private;
    if state.windows.values().any(is_private) {
        return;
    }
    let Some(private) = state.private.take() else {
        return;
    };
    state.private_exceptions.clear();
    for profile in private.profiles() {
        if state.grants.for_profile(profile.id).next().is_some() {
            state.grants.reset_profile(profile.id);
        }
        if state.zooms.has_some_in(profile.id) {
            state.zooms.retain_profiles(|other| other != profile.id);
        }
    }
}

fn settle_window(ctx: &mut Context<'_>, id: WindowId, before: Option<&Glimpse>) {
    let Some(kind) = ctx.state.window(id).map(|window| window.kind) else {
        return;
    };
    let usual_space = first_space(ctx, kind);
    // Taken out so that it can be compared with the rest of the state while it changes.
    let Some(mut window) = ctx.state.windows.remove(&id) else {
        return;
    };
    let state = &mut *ctx.state;
    if state.workspace_of(&window).space(window.space).is_none() {
        window.space = usual_space;
    }
    if kind != WindowKind::Mini {
        succeed(state, &mut window, before);
        remember(state, &mut window);
    }
    let panes = state.active_panes(&window);
    let preview = window.preview.filter(|preview| {
        let is_over = |opener| panes.contains(&opener);
        state.pages.contains_key(&preview.tab) && preview.opener.is_none_or(is_over)
    });
    window.preview = preview;
    window.page_menu.take_if(|menu| {
        let is_preview = preview.is_some_and(|preview| preview.tab == menu.tab);
        !is_preview && !panes.contains(&menu.tab)
    });
    let covering = window.covering_tab;
    ctx.state.windows.insert(id, window);
    for tab in &panes {
        tabs::load(ctx, *tab);
    }
    let covers = |tab: TabId| {
        let live = ctx.state.page(tab);
        panes.contains(&tab) && live.is_some_and(|live| !live.page.is_broken())
    };
    if covering.is_some_and(|tab| !covers(tab)) {
        browsing::leave_fullscreen(ctx, id);
    }
}

/// Keeps the recent tabs of a window to what still exists, the one on screen first.
fn remember(state: &State, window: &mut Window) {
    let workspace = state.workspace_of(window);
    window.recent.retain(|tab| workspace.tab(*tab).is_some());
    if let Some(tab) = state.active_tab(window)
        && window.recent.first() != Some(&tab)
    {
        window.recent.retain(|other| *other != tab);
        window.recent.insert(0, tab);
    }
}

/// A page keeps its cookies to its profile: a tab that changes profile loads again in the new one.
fn change_storage(ctx: &mut Context<'_>) {
    let private = ctx.state.private.as_ref();
    let private = private.map(|private| (WindowKind::Private, private.locations()));
    let known = [(WindowKind::Main, ctx.state.workspace.locations())];
    let known: Vec<_> = known.into_iter().chain(private).collect();
    let storage_of = |tab: &TabId| {
        let mut found = known.iter();
        found.find_map(|(kind, all)| Some(storage_kind(*kind, all.get(tab)?.profile)))
    };
    let pages = ctx.state.pages.iter();
    let moved: Vec<_> = pages
        .filter_map(|(tab, live)| {
            let storage = storage_of(tab)?;
            (storage != live.storage).then_some((*tab, storage))
        })
        .collect();
    for (tab, storage) in moved {
        if let Some(old) = ctx.state.pages.remove(&tab) {
            let mut live = LivePage::new(tab, old.page.url, storage, old.shown_at);
            live.title = old.title;
            live.favicon = old.favicon;
            live.page.loading = true;
            live.page.muted = old.page.muted;
            ctx.state.pages.insert(tab, live);
        }
    }
}

/// Closes the pages that are in no space, no preview and no mini window.
fn drop_orphans(state: &mut State) {
    let held: BTreeSet<TabId> = state
        .windows
        .values()
        .flat_map(|window| [window.mini_tab, window.preview.map(|preview| preview.tab)])
        .flatten()
        .collect();
    let orphans: Vec<_> = state
        .pages
        .keys()
        .filter(|tab| !held.contains(tab) && state.workspace_with(**tab).is_none())
        .copied()
        .collect();
    for tab in orphans {
        state.pages.remove(&tab);
    }
}
