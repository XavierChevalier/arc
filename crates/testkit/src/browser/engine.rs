use solstice_application::ports::engine::{
    EngineEvent, EngineRequest, Injection, NetworkPolicy, StorageKind,
};
use solstice_domain::geometry::Size;
use solstice_domain::ids::TabId;
use std::collections::BTreeMap;

/// What the engine knows about a page.
#[derive(Clone, Debug, PartialEq)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "independent facts about the page"
)]
pub struct FakePage {
    pub url: String,
    pub storage: StorageKind,
    pub visible: bool,
    pub size: Size,
    pub scale: f32,
    pub zoom: f64,
    pub muted: bool,
    pub dark: bool,
    pub video_only: bool,
    pub site: Option<String>,
}

/// Follows orders and closes pages without discussion. Everything else has to be reported by the
/// test.
#[derive(Debug, Default)]
pub struct FakeEngine {
    pages: BTreeMap<TabId, FakePage>,
    policy: NetworkPolicy,
    injections: Vec<Injection>,
    facts: Vec<EngineEvent>,
}

impl FakeEngine {
    pub fn page(&self, tab: TabId) -> Option<&FakePage> {
        self.pages.get(&tab)
    }

    pub fn open_pages(&self) -> Vec<TabId> {
        self.pages.keys().copied().collect()
    }

    pub fn visible_pages(&self) -> Vec<TabId> {
        self.pages
            .iter()
            .filter(|(_, page)| page.visible)
            .map(|(tab, _)| *tab)
            .collect()
    }

    pub const fn policy(&self) -> &NetworkPolicy {
        &self.policy
    }

    pub fn injections(&self) -> &[Injection] {
        &self.injections
    }

    pub(super) fn obey(&mut self, request: EngineRequest) {
        match request {
            EngineRequest::Open { tab, url, storage } => {
                let page = FakePage {
                    url,
                    storage,
                    visible: false,
                    size: Size::default(),
                    scale: 1.0,
                    zoom: 1.0,
                    muted: false,
                    dark: false,
                    video_only: false,
                    site: None,
                };
                self.pages.insert(tab, page);
            }
            EngineRequest::Close { tab } => {
                if self.pages.remove(&tab).is_some() {
                    self.facts.push(EngineEvent::Closed { tab });
                }
            }
            EngineRequest::SetNetworkPolicy(policy) => self.policy = policy,
            EngineRequest::SetInjections(injections) => self.injections = injections,
            EngineRequest::Navigate { tab, url } => self.change(tab, |page| page.url = url),
            EngineRequest::SetVisible { tab, visible } => {
                self.change(tab, |page| page.visible = visible);
            }
            EngineRequest::Resize { tab, size, scale } => self.change(tab, |page| {
                page.size = size;
                page.scale = scale;
            }),
            EngineRequest::SetZoom { tab, factor } => self.change(tab, |page| page.zoom = factor),
            EngineRequest::SetMuted { tab, muted } => self.change(tab, |page| page.muted = muted),
            EngineRequest::SetColorScheme { tab, dark } => {
                self.change(tab, |page| page.dark = dark);
            }
            EngineRequest::IsolateVideo { tab, isolated } => {
                self.change(tab, |page| page.video_only = isolated);
            }
            EngineRequest::KeepOnSite { tab, site } => self.change(tab, |page| page.site = site),
            _ => {}
        }
    }

    pub(super) fn take_facts(&mut self) -> Vec<EngineEvent> {
        std::mem::take(&mut self.facts)
    }

    fn change(&mut self, tab: TabId, change: impl FnOnce(&mut FakePage)) {
        if let Some(page) = self.pages.get_mut(&tab) {
            change(page);
        }
    }
}
