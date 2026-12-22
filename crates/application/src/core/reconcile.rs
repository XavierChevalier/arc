//! Keeps the engine and the windows in step with the state.

use crate::effect::{Document, Effect, WindowRequest};
use crate::ports::engine::{EngineEvent, EngineRequest, Injection, NetworkPolicy, StorageKind};
use crate::state::{LivePage, Placement, SavedWindow, Session, State, Window, WindowKind};
use solstice_domain::geometry::Size;
use solstice_domain::ids::{TabId, WindowId};
use solstice_domain::time::Timestamp;
use solstice_domain::tweaks::compile_all;
use solstice_domain::web_address::site_of;
use std::collections::{BTreeMap, BTreeSet};

/// What the outside world was last told.
#[derive(Debug, Default)]
pub(super) struct Mirror {
    pages: BTreeMap<TabId, Told>,
    /// Pages let go of that are not gone yet. Until then their tab cannot have another one.
    leaving: BTreeSet<TabId>,
    windows: BTreeMap<WindowId, String>,
    policy: Option<NetworkPolicy>,
    tweaks: Option<u64>,
    session: Option<Session>,
}

/// What a fact reported by the engine is about.
pub(super) enum Heard {
    /// Something the features must know.
    News,
    /// The end of the page a tab had before its present one.
    Previous,
    /// A question that only has one answer.
    Answered(EngineRequest),
}

/// About one page.
#[derive(Clone, Debug, PartialEq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "independent facts about the page"
)]
struct Told {
    storage: StorageKind,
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
const fn unseen(storage: StorageKind) -> Told {
    Told {
        storage,
        visible: false,
        size: Size::new(1_024.0, 768.0),
        scale: 1.0,
        zoom: 1.0,
        muted: false,
        dark: false,
        video_only: false,
        site: None,
    }
}

impl Mirror {
    /// Listens to the engine first: what a page that was let go still has to say is not for the
    /// features.
    pub(super) fn hear(&mut self, fact: &EngineEvent, state: &State) -> Heard {
        match fact {
            // Nobody sees the page any more: there is nobody to ask.
            EngineEvent::LeavePageAsked { request, tab } if self.leaving.contains(tab) => {
                Heard::Answered(EngineRequest::AnswerLeavePage {
                    request: *request,
                    leave: true,
                })
            }
            EngineEvent::Closed { tab } => {
                self.pages.remove(tab);
                if self.leaving.remove(tab) && state.pages.contains_key(tab) {
                    Heard::Previous
                } else {
                    Heard::News
                }
            }
            _ => Heard::News,
        }
    }

    pub(super) fn catch_up(&mut self, state: &mut State, now: Timestamp) -> Vec<Effect> {
        let mut effects = self.engine_settings(state);
        self.windows(state, &mut effects);
        self.pages(state, now, &mut effects);
        self.save_session(state, &mut effects);
        effects
    }

    fn engine_settings(&mut self, state: &State) -> Vec<Effect> {
        let mut requests = Vec::new();
        let policy = NetworkPolicy {
            block_trackers: state.settings.block_trackers,
            tracker_exceptions: state.tracker_exceptions().cloned().collect(),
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
        self.let_go(state, effects);
        let dark: BTreeMap<_, _> = state
            .windows
            .values()
            .map(|window| (window.id, state.wants_dark_pages(window)))
            .collect();
        let covered: BTreeSet<_> = state
            .windows
            .values()
            .filter_map(|window| window.covered.then_some(window.id))
            .collect();
        let usually_dark = state.scheme() == solstice_domain::theme::Scheme::Dark;
        let sites = kept_sites(state);
        for (tab, page) in &mut state.pages {
            if self.leaving.contains(tab) {
                continue;
            }
            let placement = placements.get(tab);
            let told = self.pages.get(tab).cloned();
            let is_new = told.is_none();
            if is_new {
                effects.push(Effect::Engine(EngineRequest::Open {
                    tab: *tab,
                    url: page.page.url.clone(),
                    storage: page.storage,
                }));
            }
            let before = told.unwrap_or_else(|| unseen(page.storage));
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
                // A page nobody sees need not paint itself, wherever it is.
                wanted.visible = !covered.contains(&placement.window);
                wanted.size = Size::new(placement.rect.width, placement.rect.height);
                wanted.scale = placement.scale;
                wanted.video_only = placement.video_only;
                wanted.dark = dark.get(&placement.window).copied().unwrap_or(usually_dark);
            } else {
                wanted.video_only = false;
            }
            effects.extend(differences(*tab, &before, &wanted).map(Effect::Engine));
            self.pages.insert(*tab, wanted);
        }
    }

    /// Closes the pages the state no longer has, and those that change storage: a page cannot take
    /// its cookies along, so it opens again once it is gone.
    fn let_go(&mut self, state: &State, effects: &mut Vec<Effect>) {
        let is_same = |tab: &TabId, told: &Told| {
            let page = state.pages.get(tab);
            page.is_some_and(|page| page.storage == told.storage)
        };
        let gone: Vec<_> = self
            .pages
            .iter()
            .filter(|(tab, told)| !is_same(tab, told))
            .map(|(tab, _)| *tab)
            .collect();
        for tab in gone {
            self.pages.remove(&tab);
            self.leaving.insert(tab);
            effects.push(Effect::Engine(EngineRequest::Close { tab }));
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
