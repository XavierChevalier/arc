use solstice_application::ports::engine::{
    EngineEvent, EngineRequest, Injection, NetworkPolicy, RequestId, StorageKind,
};
use solstice_domain::geometry::Size;
use solstice_domain::ids::TabId;
use solstice_domain::page::Zooms;
use std::collections::{BTreeMap, BTreeSet};

/// Far from the numbers tests choose for their own questions.
const FIRST_QUESTION: u64 = 1_000_000;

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
    pub muted: bool,
    pub dark: bool,
    pub video_only: bool,
    pub site: Option<String>,
}

/// Follows orders and closes pages without discussion, except those with unsaved changes. Everything
/// else has to be reported by the test.
#[derive(Debug, Default)]
pub struct FakeEngine {
    pages: BTreeMap<TabId, FakePage>,
    policy: NetworkPolicy,
    injections: Vec<Injection>,
    zooms: Zooms,
    facts: Vec<EngineEvent>,
    unsaved: BTreeSet<TabId>,
    /// Pages that asked whether to close, by question.
    asking: Vec<(RequestId, TabId)>,
    asked: u64,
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

    pub const fn zooms(&self) -> &Zooms {
        &self.zooms
    }

    pub(super) fn hold(&mut self, tab: TabId) {
        self.unsaved.insert(tab);
    }

    pub(super) fn obey(&mut self, request: EngineRequest) {
        match request {
            // Like Chromium, which is still closing the previous page of the tab.
            EngineRequest::Open { tab, .. } if self.pages.contains_key(&tab) => {}
            EngineRequest::Open { tab, url, storage } => {
                let page = FakePage {
                    url,
                    storage,
                    visible: false,
                    size: Size::default(),
                    scale: 1.0,
                    muted: false,
                    dark: false,
                    video_only: false,
                    site: None,
                };
                self.pages.insert(tab, page);
            }
            EngineRequest::Close { tab } => self.close(tab),
            EngineRequest::AnswerLeavePage { request, leave } => {
                let asking = self.asking.iter().find(|(asked, _)| *asked == request);
                if let Some((_, tab)) = asking.copied() {
                    self.asking.retain(|(asked, _)| *asked != request);
                    if leave {
                        self.remove(tab);
                    }
                }
            }
            EngineRequest::SetNetworkPolicy(policy) => self.policy = policy,
            EngineRequest::SetInjections(injections) => self.injections = injections,
            EngineRequest::SetZooms(zooms) => self.zooms = zooms,
            EngineRequest::Navigate { tab, url } => self.change(tab, |page| page.url = url),
            EngineRequest::SetVisible { tab, visible } => {
                self.change(tab, |page| page.visible = visible);
            }
            EngineRequest::Resize { tab, size, scale } => self.change(tab, |page| {
                page.size = size;
                page.scale = scale;
            }),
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

    /// A page with something to lose asks first, and only once.
    fn close(&mut self, tab: TabId) {
        let is_asking = self.asking.iter().any(|(_, asking)| *asking == tab);
        if !self.unsaved.contains(&tab) || is_asking {
            self.remove(tab);
            return;
        }
        let request = RequestId(FIRST_QUESTION + self.asked);
        self.asked += 1;
        self.asking.push((request, tab));
        self.facts
            .push(EngineEvent::LeavePageAsked { request, tab });
    }

    fn remove(&mut self, tab: TabId) {
        self.asking.retain(|(_, asking)| *asking != tab);
        self.unsaved.remove(&tab);
        if self.pages.remove(&tab).is_some() {
            self.facts.push(EngineEvent::Closed { tab });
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
