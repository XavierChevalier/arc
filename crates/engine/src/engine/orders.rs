//! Orders about the engine as a whole, and those that create or close pages.

use super::clearing::Clearing;
use super::requests::{answer, target};
use super::{CefEngine, Opening, Task};
use crate::devtools::{FRONT_END, tweaks_script};
use crate::handlers::download::Wish;
use crate::mapping::address::{inspected_tab, user_may_open};
use crate::page::{Page, Role};
use crate::questions::Topic;
use solstice_application::ports::engine::{
    EngineEvent, EngineRequest, Injection, NetworkPolicy, RequestId, StorageKind,
};
use solstice_domain::ids::TabId;
use solstice_domain::page::Zooms;
use std::sync::Arc;

impl CefEngine {
    pub(super) fn order(&mut self, request: EngineRequest) {
        match request {
            EngineRequest::Open { tab, url, storage } => self.open(tab, url, storage),
            EngineRequest::Close { tab } => self.close(tab),
            EngineRequest::SetInjections(injections) => self.set_injections(&injections),
            EngineRequest::SetNetworkPolicy(policy) => self.set_policy(policy),
            EngineRequest::SetZooms(zooms) => self.set_zooms(zooms),
            EngineRequest::AcceptDownload { download, path } => {
                self.shared.transfers.accept(download, &path);
            }
            EngineRequest::PauseDownload(download) => {
                self.shared.transfers.order(download, Wish::Pause);
            }
            EngineRequest::ResumeDownload(download) => {
                self.shared.transfers.order(download, Wish::Run);
            }
            EngineRequest::CancelDownload(download) => {
                self.shared.transfers.order(download, Wish::Cancel);
            }
            EngineRequest::ClearData {
                profile,
                origin,
                cookies,
                cache,
            } => {
                let clearing = Clearing {
                    origin,
                    cookies,
                    cache,
                };
                self.clear(StorageKind::Persistent(profile), clearing.clone());
                let private = StorageKind::Ephemeral(profile);
                if self.storages.existing(private).is_some() {
                    self.clear(private, clearing);
                }
            }
            EngineRequest::AnswerPermission { request, allow } => {
                if let Some(page) = self.asker(request, Topic::Permission) {
                    page.answer_permission(request, allow);
                }
            }
            EngineRequest::AnswerFiles { request, paths } => {
                if let Some(page) = self.asker(request, Topic::Files) {
                    page.answer_files(request, &paths);
                }
            }
            EngineRequest::AnswerLeavePage { request, leave } => {
                self.answer_leaving(request, leave);
            }
            request => match target(&request).map(|tab| self.pages.get(&tab)) {
                Some(Some(page)) => page.obey(request),
                Some(None) => {}
                None => answer(&self.shared, request),
            },
        }
    }

    fn open(&mut self, tab: TabId, address: String, storage: StorageKind) {
        if self.pages.contains_key(&tab) || !user_may_open(&address) {
            tracing::warn!("a page was not opened: its tab is taken or its address is a script");
            return;
        }
        if let Some(inspected) = inspected_tab(&address) {
            self.inspect(tab, TabId(inspected), storage);
        } else if let Some(page) = self.shared.popups.claim(&address, storage) {
            page.claim(tab);
            self.pages.insert(tab, page);
        } else {
            let page = Page::new(&self.shared, Role::Content, storage, Some(tab));
            self.pages.insert(tab, Arc::clone(&page));
            self.begin(page, Task::Show(address));
        }
    }

    pub(super) fn begin(&mut self, page: Arc<Page>, task: Task) {
        self.opening.push(Opening { page, task });
        self.open_ready_pages();
        // The storage may become ready without anything else to report.
        self.shared.outbox.request_collection();
    }

    fn inspect(&mut self, tab: TabId, inspected: TabId, storage: StorageKind) {
        let subject = self.pages.get(&inspected).filter(|page| {
            page.role == Role::Content && page.browser().is_some() && page.inspector().is_none()
        });
        let Some(subject) = subject else {
            self.shared.outbox.push(EngineEvent::Closed { tab });
            return;
        };
        let page = Page::new(&self.shared, Role::DevTools, storage, Some(tab));
        page.inspect(subject);
        self.pages.insert(tab, Arc::clone(&page));
        self.begin(page, Task::Show(FRONT_END.to_owned()));
    }

    fn close(&mut self, tab: TabId) {
        let Some(page) = self.pages.get(&tab) else {
            return;
        };
        if page.browser().is_none() {
            page.closed();
        } else {
            page.close();
        }
    }

    fn set_injections(&self, injections: &[Injection]) {
        self.shared.set_tweaks(tweaks_script(injections));
        for page in self.everyone() {
            page.injections_changed();
        }
    }

    fn set_policy(&self, wishes: NetworkPolicy) {
        self.storages.apply(&wishes);
        self.shared.change_policy(|policy| policy.wishes = wishes);
        for page in self.everyone() {
            page.policy_changed();
        }
    }

    fn set_zooms(&self, zooms: Zooms) {
        self.shared.set_zooms(zooms);
        for page in self.everyone() {
            page.apply_zoom();
        }
    }

    fn clear(&mut self, storage: StorageKind, clearing: Clearing) {
        if clearing.origin.is_none() {
            self.storages.forget_visits(storage);
        }
        let page = Page::new(&self.shared, Role::Errand, storage, None);
        self.others.push(Arc::clone(&page));
        self.begin(page, Task::Clear(clearing));
    }

    /// The page a question comes from.
    fn asker(&self, request: RequestId, topic: Topic) -> Option<Arc<Page>> {
        let key = self.shared.questions.asker(request, topic)?;
        self.pages.values().find(|page| page.key == key).cloned()
    }

    fn answer_leaving(&self, request: RequestId, leave: bool) {
        let asker = self.asker(request, Topic::LeavePage);
        let question = self.shared.questions.take(request, Topic::LeavePage);
        if let (Some(page), Some((_, question))) = (asker, question) {
            page.answer_leaving(question, leave);
        }
    }
}
