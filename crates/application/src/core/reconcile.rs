//! Keeps the engine and the windows in step with the state.

use crate::effect::{Document, Effect, WindowRequest};
use crate::ports::engine::{EngineRequest, Injection, NetworkPolicy, StorageKind};
use crate::state::{LivePage, Placement, SavedWindow, Session, State, Window, WindowKind};
use solstice_domain::geometry::Size;
use solstice_domain::ids::{TabId, WindowId};
use solstice_domain::time::Timestamp;
use solstice_domain::tweaks::compile_all;
use solstice_domain::web_address::site_of;
use std::collections::BTreeMap;

/// What the outside world was last told.
#[derive(Debug, Default)]
pub(super) struct Mirror {
    pages: BTreeMap<TabId, Opened>,
    /// Pages asked to close, until the engine says that they are gone, and whether they were asked
    /// twice. A tab cannot have another page before.
    leaving: BTreeMap<TabId, bool>,
    windows: BTreeMap<WindowId, String>,
    policy: Option<NetworkPolicy>,
    tweaks: Option<u64>,
    session: Option<Session>,
}

/// A page of the engine.
#[derive(Debug)]
struct Opened {
    storage: StorageKind,
    /// It closed without being asked.
    gone: bool,
    told: Told,
}

/// About one page.
#[derive(Clone, Debug, PartialEq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "independent facts about the page"
)]
struct Told {
    visible: bool,
    size: Size,
    scale: f32,
    zoom: f64,
    muted: bool,
    dark: bool,
    video_only: bool,
    /// The site a kept tab must not leave.
    site: Option<String>,
}

/// Pages that were never shown are laid out as if they were in a usual window.
const UNSEEN: Told = Told {
    visible: false,
    size: Size::new(1_024.0, 768.0),
    scale: 1.0,
    zoom: 1.0,
    muted: false,
    dark: false,
    video_only: false,
    site: None,
};

impl Mirror {
    pub(super) fn catch_up(&mut self, state: &mut State, now: Timestamp) -> Vec<Effect> {
        let mut effects = self.engine_settings(state);
        self.windows(state, &mut effects);
        self.pages(state, now, &mut effects);
        self.save_session(state, &mut effects);
        effects
    }

    /// The engine says that a page is gone. Returns whether it was asked to close it.
    pub(super) fn closed(&mut self, tab: TabId) -> bool {
        if let Some(opened) = self.pages.get_mut(&tab) {
            opened.gone = true;
        }
        self.leaving.remove(&tab).is_some()
    }

    fn engine_settings(&mut self, state: &State) -> Vec<Effect> {
        let mut requests = Vec::new();
        let policy = NetworkPolicy {
            block_trackers: state.settings.block_trackers,
            tracker_exceptions: state.settings.tracker_exceptions.clone(),
            block_third_party_cookies: state.settings.block_third_party_cookies,
            global_privacy_control: state.settings.global_privacy_control,
        };
        if self.policy.as_ref() != Some(&policy) {
            requests.push(EngineRequest::SetNetworkPolicy(policy.clone()));
            self.policy = Some(policy);
        }
        if self.tweaks != Some(state.tweaks.revision()) {
            let injections = compile_all(&state.tweaks)
                .into_iter()
                .map(|tweak| Injection {
                    host: tweak.host,
                    css: tweak.css,
                    script: tweak.script,
                });
            requests.push(EngineRequest::SetInjections(injections.collect()));
            self.tweaks = Some(state.tweaks.revision());
        }
        requests.into_iter().map(Effect::Engine).collect()
    }

    fn windows(&mut self, state: &State, effects: &mut Vec<Effect>) {
        let gone: Vec<_> = self
            .windows
            .keys()
            .filter(|id| !state.windows.contains_key(id))
            .copied()
            .collect();
        for id in gone {
            self.windows.remove(&id);
            effects.push(Effect::Window(id, WindowRequest::Close));
        }
        for window in state.windows.values() {
            let title = title(state, window);
            let known = self.windows.get(&window.id);
            if known.is_none() {
                let (kind, placement) = (window.kind, window.placement);
                effects.push(Effect::Window(
                    window.id,
                    WindowRequest::Open { kind, placement },
                ));
            }
            if known != Some(&title) {
                effects.push(Effect::Window(
                    window.id,
                    WindowRequest::SetTitle(title.clone()),
                ));
                self.windows.insert(window.id, title);
            }
        }
    }

    fn pages(&mut self, state: &mut State, now: Timestamp, effects: &mut Vec<Effect>) {
        let placements = state.placements();
        self.close_pages(state, effects);
        let dark: BTreeMap<_, _> = state
            .windows
            .values()
            .map(|window| (window.id, state.wants_dark_pages(window)))
            .collect();
        let usually_dark = state.scheme() == solstice_domain::theme::Scheme::Dark;
        let sites = kept_sites(state);
        for (tab, page) in &mut state.pages {
            if self.leaving.contains_key(tab) {
                continue;
            }
            let placement = placements.get(tab);
            let opened = self.pages.remove(tab);
            let is_new = opened.is_none();
            let (gone, before) =
                opened.map_or((false, UNSEEN), |opened| (opened.gone, opened.told));
            if is_new {
                effects.push(Effect::Engine(EngineRequest::Open {
                    tab: *tab,
                    url: page.page.url.clone(),
                    storage: page.storage,
                }));
            }
            let mut wanted = Told {
                visible: false,
                zoom: page.page.zoom,
                muted: page.page.muted,
                site: sites.get(tab).cloned(),
                ..before.clone()
            };
            if is_new {
                wanted.dark = usually_dark;
            }
            if let Some(placement) = placement.filter(|placement| is_real(placement)) {
                page.shown_at = now;
                wanted.visible = true;
                wanted.size = Size::new(placement.rect.width, placement.rect.height);
                wanted.scale = placement.scale;
                wanted.video_only = placement.video_only;
                wanted.dark = dark.get(&placement.window).copied().unwrap_or(usually_dark);
            } else {
                wanted.video_only = false;
            }
            effects.extend(differences(*tab, &before, &wanted).map(Effect::Engine));
            let opened = Opened {
                storage: page.storage,
                gone,
                told: wanted,
            };
            self.pages.insert(*tab, opened);
        }
    }

    /// Closes the pages the state no longer has, and those that must open in another storage.
    fn close_pages(&mut self, state: &State, effects: &mut Vec<Effect>) {
        let is_wanted = |tab: &TabId, opened: &Opened| {
            let page = state.pages.get(tab);
            page.is_some_and(|page| page.storage == opened.storage)
        };
        let closed: Vec<_> = self
            .pages
            .extract_if(.., |tab, opened| !is_wanted(tab, opened))
            .collect();
        for (tab, opened) in closed {
            if !opened.gone {
                self.leaving.insert(tab, false);
                effects.push(Effect::Engine(EngineRequest::Close { tab }));
            }
        }
        // The user is waiting for what comes next: a page asked twice leaves without a question.
        for (tab, asked_twice) in &mut self.leaving {
            if state.pages.contains_key(tab) && !*asked_twice {
                *asked_twice = true;
                effects.push(Effect::Engine(EngineRequest::Close { tab: *tab }));
            }
        }
    }

    fn save_session(&mut self, state: &State, effects: &mut Vec<Effect>) {
        let windows: Vec<_> = state
            .focus_order
            .iter()
            .filter_map(|id| state.window(*id))
            .filter(|window| window.kind == WindowKind::Main)
            .map(saved)
            .collect();
        // Closing the last window ends the session: what it showed is what comes back.
        let windows = match &self.session {
            Some(last) if windows.is_empty() => last.windows.clone(),
            _ => windows,
        };
        let session = Session {
            windows,
            welcomed: state.welcome == crate::features::import::WelcomeStep::Ready,
        };
        if self.session.as_ref() == Some(&session) {
            return;
        }
        effects.push(Effect::Save(Box::new(Document::Session(session.clone()))));
        self.session = Some(session);
    }
}

/// Tabs that stay in the sidebar keep to the site they were pinned on, when the user wants it.
fn kept_sites(state: &State) -> BTreeMap<TabId, String> {
    if !state.settings.preview_from_pinned {
        return BTreeMap::new();
    }
    state
        .pages
        .keys()
        .filter_map(|tab| {
            let home = state.workspace_with(*tab)?.tab(*tab)?.home_url.as_deref()?;
            Some((*tab, site_of(home)?))
        })
        .collect()
}

fn is_real(placement: &Placement) -> bool {
    placement.rect.width >= 1.0 && placement.rect.height >= 1.0
}

fn differences(tab: TabId, before: &Told, wanted: &Told) -> impl Iterator<Item = EngineRequest> {
    let resized = before.size != wanted.size || before.scale.to_bits() != wanted.scale.to_bits();
    let (size, scale) = (wanted.size, wanted.scale);
    [
        (before.dark != wanted.dark).then_some(EngineRequest::SetColorScheme {
            tab,
            dark: wanted.dark,
        }),
        resized.then_some(EngineRequest::Resize { tab, size, scale }),
        (before.zoom.to_bits() != wanted.zoom.to_bits()).then_some(EngineRequest::SetZoom {
            tab,
            factor: wanted.zoom,
        }),
        (before.muted != wanted.muted).then_some(EngineRequest::SetMuted {
            tab,
            muted: wanted.muted,
        }),
        (before.video_only != wanted.video_only).then_some(EngineRequest::IsolateVideo {
            tab,
            isolated: wanted.video_only,
        }),
        (before.site != wanted.site).then_some(EngineRequest::KeepOnSite {
            tab,
            site: wanted.site.clone(),
        }),
        (before.visible != wanted.visible).then_some(EngineRequest::SetVisible {
            tab,
            visible: wanted.visible,
        }),
    ]
    .into_iter()
    .flatten()
}

fn title(state: &State, window: &Window) -> String {
    state
        .active_tab(window)
        .and_then(|tab| {
            let workspace = state.workspace_of(window);
            match state.page(tab) {
                Some(LivePage { title, .. }) if workspace.tab(tab).is_none() => Some(title.clone()),
                _ => workspace
                    .display_title(tab)
                    .map(std::borrow::Cow::into_owned),
            }
        })
        .unwrap_or_default()
}

fn saved(window: &Window) -> SavedWindow {
    SavedWindow {
        space: window.space,
        active: window.active.clone(),
        sidebar_docked: window.sidebar.docked,
        sidebar_width: window.sidebar.width,
        placement: window.placement,
    }
}

/// The storage a page of a window uses.
pub(crate) const fn storage_kind(
    window: WindowKind,
    profile: solstice_domain::ids::ProfileId,
) -> StorageKind {
    match window {
        WindowKind::Private => StorageKind::Ephemeral(profile),
        WindowKind::Main | WindowKind::Mini => StorageKind::Persistent(profile),
    }
}
