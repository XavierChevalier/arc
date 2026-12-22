//! What must hold after anything that happens.

use super::world::{SECRET, World};
use solstice_application::Effect;
use solstice_application::effect::SystemRequest;
use solstice_application::ports::engine::StorageKind;
use solstice_application::state::{SavedWindow, State, Window, WindowKind};
use solstice_domain::ids::TabId;
use solstice_domain::workspace::Workspace;
use solstice_testkit::browser::Browser;
use std::collections::BTreeSet;

/// The promises that are not kept.
pub(super) fn broken(world: &mut World) -> Vec<String> {
    let mut broken = Vec::new();
    for effect in world.listen() {
        if matches!(effect, Effect::History(_)) && has_secret(&effect) {
            broken.push(format!("the history learns {effect:?}"));
        }
        if matches!(effect, Effect::System(SystemRequest::Fetch { .. })) && has_secret(&effect) {
            broken.push(format!("a private window has {effect:?} fetched"));
        }
    }
    let state = world.browser.state();
    let workspaces = [Some(&*state.workspace), state.private.as_ref()];
    for workspace in workspaces.into_iter().flatten() {
        broken.extend(workspace.violations().iter().map(ToString::to_string));
    }
    for window in state.windows.values() {
        broken.extend(about_window(state, window));
    }
    broken.extend(about_focus(state));
    broken.extend(about_leftovers(state));
    broken.extend(about_pages(&world.browser));
    if world.browser.documents().workspace.as_ref() != Some(&*state.workspace) {
        broken.push("a change of the sidebar was not saved".into());
    }
    if has_secret(world.browser.documents()) {
        broken.push("a document knows what was seen in private".into());
    }
    broken
}

fn has_secret(anything: &impl std::fmt::Debug) -> bool {
    format!("{anything:?}").contains(SECRET)
}

fn about_focus(state: &State) -> Option<String> {
    let ordered: BTreeSet<_> = state.focus_order.iter().collect();
    let is_exact = ordered.len() == state.focus_order.len()
        && ordered == state.windows.keys().collect::<BTreeSet<_>>();
    let order = &state.focus_order;
    (!is_exact).then(|| format!("the windows are not {order:?}"))
}

/// What depends on a page or a tab leaves with it.
fn about_leftovers(state: &State) -> Vec<String> {
    let mut broken = Vec::new();
    for prompt in &state.prompts {
        if state.page(prompt.tab).is_none() {
            broken.push(format!("{:?} asks something and is gone", prompt.tab));
        }
    }
    if let Some(player) = &state.mini_player
        && (state.page(player.tab).is_none() || state.window(player.window).is_none())
    {
        broken.push(format!("the film of {:?} is gone", player.tab));
    }
    for window in state.windows.values() {
        let workspace = state.workspace_of(window);
        for item in &window.sidebar.selection {
            if workspace.locate(*item).is_none() {
                broken.push(format!("{item:?} is selected and gone"));
            }
        }
    }
    broken
}

fn about_window(state: &State, window: &Window) -> Vec<String> {
    let mut broken = Vec::new();
    let workspace = state.workspace_of(window);
    let id = window.id;
    if workspace.space(window.space).is_none() {
        broken.push(format!("{id:?} is on a space that does not exist"));
    }
    for (space, tab) in &window.active {
        if !shows(workspace, *tab) || workspace.space(*space).is_none() {
            broken.push(format!("{id:?} shows {tab:?} in {space:?}"));
        }
    }
    for tab in window.recent.iter().filter(|tab| !shows(workspace, **tab)) {
        broken.push(format!("{id:?} remembers {tab:?}"));
    }
    for tab in state.active_panes(window) {
        let is_internal = state.internal_page(tab).is_some();
        if state.page(tab).is_some() == is_internal {
            broken.push(format!("{tab:?} is on screen, alive or not as it should"));
        }
    }
    if window.kind == WindowKind::Mini && window.mini_tab.is_none() && window.overlay.is_none() {
        broken.push(format!("{id:?} is empty"));
    }
    if let Some(preview) = &window.preview
        && state.page(preview.tab).is_none()
    {
        broken.push(format!("{id:?} previews nothing"));
    }
    if window
        .covering_tab
        .is_some_and(|tab| !state.active_panes(window).contains(&tab))
    {
        broken.push(format!("{id:?} is covered by a page it does not show"));
    }
    broken
}

fn shows(workspace: &Workspace, tab: TabId) -> bool {
    workspace.tab(tab).is_some()
}

fn about_pages(browser: &Browser) -> Vec<String> {
    let state = browser.state();
    let mut broken = Vec::new();
    let windows = state.windows.values();
    let floating: BTreeSet<TabId> = windows
        .flat_map(|window| [window.mini_tab, window.preview.map(|preview| preview.tab)])
        .flatten()
        .collect();
    for (tab, live) in &state.pages {
        let owner = state.workspace_with(*tab);
        if owner.is_none() && !floating.contains(tab) {
            broken.push(format!("{tab:?} is alive for nobody"));
        }
        if let Some(owner) = owner {
            let is_in_private = !std::ptr::eq(owner, &raw const *state.workspace);
            let profile = owner.locate(*tab).unwrap().profile;
            let expected = if is_in_private {
                StorageKind::Ephemeral(profile)
            } else {
                StorageKind::Persistent(profile)
            };
            if live.storage != expected {
                broken.push(format!("{tab:?} is not in the storage of its space"));
            }
        }
        if state.internal_page(*tab).is_some() {
            broken.push(format!("{tab:?} is alive and drawn by the browser"));
        }
        if live.title.contains(SECRET) && !live.is_private() {
            broken.push(format!("{tab:?} left the private windows"));
        }
    }
    let alive: Vec<TabId> = state.pages.keys().copied().collect();
    if browser.engine().open_pages() != alive {
        broken.push(format!("the engine has other pages than {alive:?}"));
    }
    let on_screen: BTreeSet<TabId> = state.placements().into_keys().collect();
    for tab in browser.engine().visible_pages() {
        if !on_screen.contains(&tab) {
            broken.push(format!("{tab:?} draws without being seen"));
        }
    }
    for tab in browser.engine().open_pages() {
        let page = browser.engine().page(tab);
        let leaks = page.is_some_and(|page| {
            page.url.contains(SECRET) && !matches!(page.storage, StorageKind::Ephemeral(_))
        });
        if leaks {
            broken.push(format!("{tab:?} loads a private address in a profile"));
        }
    }
    broken
}

/// What the user finds again at the next launch.
#[derive(Debug, PartialEq)]
pub(super) struct Kept {
    workspace: Workspace,
    windows: Vec<SavedWindow>,
}

impl Kept {
    pub(super) fn of(browser: &Browser) -> Self {
        let documents = browser.documents();
        let mut workspace = documents.workspace.clone().expect("nothing was saved");
        let mut windows = documents.session.windows.clone();
        let shown = windows.iter().filter_map(|it| it.active.get(&it.space));
        let shown: Vec<_> = shown.map(|tab| workspace.row_of(*tab)).collect();
        // Those that were only kept by what they played leave with it.
        workspace.expire(&shown, browser.now());
        let tabs: Vec<_> = workspace.tabs().map(|tab| tab.id).collect();
        for tab in tabs {
            // Coming back on screen counts as being used.
            workspace.touch(tab, browser.now()).unwrap();
        }
        for window in &mut windows {
            // The session ends with the last window, but tabs may still expire or go elsewhere.
            window.active.retain(|space, tab| {
                let profile = workspace.space(*space).map(|space| space.profile);
                workspace.locate(*tab).is_some_and(|location| {
                    location.space.unwrap_or(*space) == *space && Some(location.profile) == profile
                })
            });
        }
        Self { workspace, windows }
    }
}

/// Everything that can be drawn or saved, to tell whether something changed.
pub(super) fn seen(browser: &Browser) -> String {
    let state = browser.state();
    let screen = (&state.windows, &state.focus_order, &state.mini_player);
    let tabs = (&state.pages, &state.private, &state.prompts);
    let pages = (&state.library, &state.settings_form, &state.import);
    format!("{screen:?}{tabs:?}{pages:?}{:?}", browser.documents())
}
