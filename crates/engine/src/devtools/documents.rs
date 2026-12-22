//! What happens in the documents our script runs in.

use super::media::Change;
use super::protocol::{Command, evaluate};
use super::scripts;
use super::session::Slot;
use super::signal::{self, Signal};
use super::worlds::{Announcement, Document, Session};
use crate::filter::hiding;
use crate::locks::lock;
use crate::page::{Page, Role};
use serde_json::json;
use solstice_application::ports::engine::{EngineEvent, Secret};
use solstice_domain::web_address::origin_of;
use std::sync::Arc;

impl Page {
    pub(super) fn document_created(
        self: &Arc<Self>,
        session: &Session,
        announcement: Announcement,
    ) {
        let document = lock(&self.tools.state)
            .worlds
            .created(session, announcement)
            .cloned();
        if let Some(document) = document.filter(|_| self.role == Role::Content) {
            self.note_storage_of(&document);
            if lock(&self.tools.state).site.is_some() {
                self.tell_site(&document);
            }
            self.hide_elements(&document);
            self.follow_scrolls_of(&document);
        }
    }

    /// The page shows this address. It may be gone, with what it kept, before the developer tools
    /// announce its document.
    pub(crate) fn note_site_of(&self, address: &str) {
        if let Some(site) = origin_of(address).filter(|_| self.role == Role::Content) {
            self.shared.sites.note(self.storage, &site);
        }
    }

    /// What a site keeps inside another one has a key that only Chromium can tell.
    fn note_storage_of(self: &Arc<Self>, document: &Document) {
        self.shared.sites.note(self.storage, &document.origin);
        let ask = Command::new(
            "Storage.getStorageKeyForFrame",
            json!({ "frameId": document.frame }),
        );
        let id = document.unique_id.clone();
        self.ask(&document.session, &ask, move |page, reply| {
            // Without an answer, the document is gone or cannot keep anything.
            let reply = reply.unwrap_or_default();
            if let Some(key) = reply["storageKey"].as_str() {
                lock(&page.tools.state).worlds.stores_under(&id, key);
                page.shared.sites.note(page.storage, key);
            }
        });
    }

    /// A page opened by another one may keep its globals when it leaves its first, empty document.
    /// Chromium then does not run our scripts again. They notice, but only once the document is
    /// complete, which would show.
    pub(crate) fn move_scripts_in(self: &Arc<Self>) {
        let documents: Vec<_> = lock(&self.tools.state).worlds.all().cloned().collect();
        for document in documents {
            self.run(&document, &scripts::ask("moveIn", &[]));
        }
        self.refresh_script(Slot::Tweaks);
    }

    pub(super) fn documents_gone(self: &Arc<Self>) {
        let mut state = lock(&self.tools.state);
        let alive: Vec<String> = state
            .worlds
            .all()
            .map(|document| document.unique_id.clone())
            .collect();
        state.kept.retain(|document, _| alive.contains(document));
        state
            .playback
            .keep(|document| alive.iter().any(|id| id == document));
        drop(state);
        self.report_playback();
    }

    /// A script says something. It is believed only as far as Chromium confirms it.
    pub(super) fn message(self: &Arc<Self>, session: &Session, document: i64, payload: String) {
        let Some(sender) = lock(&self.tools.state)
            .worlds
            .sender(session, document)
            .cloned()
        else {
            tracing::warn!("a message did not come from our world and was dropped");
            return;
        };
        if self.role == Role::DevTools {
            self.from_front_end(sender, payload);
            return;
        }
        let Some(signal) = signal::read(&payload) else {
            tracing::warn!("a malformed message was dropped");
            return;
        };
        match signal {
            Signal::Media { media, audible } => {
                lock(&self.tools.state)
                    .playback
                    .report(&sender.unique_id, media, audible);
                self.report_playback();
            }
            Signal::Departure { url } => self.departs(url),
            Signal::Names { classes, ids } => self.hide_named(&sender, &classes, &ids),
            Signal::Print {} => self.asks_for_paper(),
            Signal::Scrolled { x, y } => self.scrolled(&sender, x, y),
            Signal::Sideways { used } => {
                let turn = lock(&self.view).turning.answer(!used);
                self.turn(turn);
            }
            Signal::PrintFrame { html } => self.sends_leaflet(&sender.origin, html),
            // The rest concerns the page itself, never a frame of another site.
            _ if sender.session != Session::Page => {}
            Signal::LoginForm {} => {
                if let Some(origin) = self.login_origin(&sender) {
                    self.report(|tab| EngineEvent::LoginFormFound { tab, origin });
                }
            }
            Signal::Login { username, password } => {
                if let Some(origin) = self.login_origin(&sender) {
                    let password = Secret::new(password);
                    self.report(|tab| EngineEvent::LoginSubmitted {
                        tab,
                        origin,
                        username,
                        password,
                    });
                }
            }
            Signal::Picked { selector } => {
                self.report(|tab| EngineEvent::ElementPicked { tab, selector });
            }
        }
    }

    /// Who answers for a frame, once its document is there.
    pub(crate) fn session_of(&self, frame: &str) -> Option<Session> {
        let state = lock(&self.tools.state);
        let mut documents = state
            .worlds
            .all()
            .filter(|document| document.frame == frame);
        documents
            .next_back()
            .map(|document| document.session.clone())
    }

    /// The origin a login belongs to, as Chromium's browser process knows it. The one announced
    /// by the document only serves to refuse frames of other sites.
    fn login_origin(&self, sender: &Document) -> Option<String> {
        lock(&self.visit)
            .recognise(&sender.origin)
            .map(str::to_owned)
    }

    fn report_playback(self: &Arc<Self>) {
        self.arrange_theatre();
        let changes = lock(&self.tools.state).playback.take_changes();
        for change in changes {
            self.report(|tab| match change {
                Change::Media(media) => EngineEvent::MediaChanged { tab, media },
                Change::Audible(audible) => EngineEvent::AudibleChanged { tab, audible },
            });
        }
    }

    /// Applies cosmetic filters to a new document. The user's exceptions are about the site in
    /// the address bar, the rules about the site of the document.
    fn hide_elements(self: &Arc<Self>, document: &Document) {
        let policy = self.shared.policy();
        let address = self.document_address();
        let Some(filter) = policy.filter_for(&address) else {
            return;
        };
        let cosmetics = filter.cosmetics(&format!("{}/", document.origin));
        let sheet = hiding(&cosmetics.selectors);
        if !sheet.is_empty() {
            self.run(document, &scripts::ask("hide", &[&sheet]));
        }
        if cosmetics.generic {
            let kept = cosmetics.kept;
            lock(&self.tools.state)
                .kept
                .insert(document.unique_id.clone(), kept);
            self.run(document, &scripts::ask("watchNames", &[]));
        }
    }

    fn hide_named(self: &Arc<Self>, document: &Document, classes: &[String], ids: &[String]) {
        let policy = self.shared.policy();
        let kept = lock(&self.tools.state)
            .kept
            .get(&document.unique_id)
            .cloned();
        let (Some(filter), Some(kept)) = (policy.filter_for(&self.document_address()), kept) else {
            return;
        };
        let sheet = hiding(filter.selectors_for(classes, ids, &kept));
        if !sheet.is_empty() {
            self.run(document, &scripts::ask("hide", &[&sheet]));
        }
    }

    /// Address of the page, including the one that is just arriving.
    fn document_address(&self) -> String {
        lock(&self.requests).latest().to_owned()
    }

    pub(super) fn run(self: &Arc<Self>, document: &Document, expression: &str) {
        self.tell(
            &document.session,
            &evaluate(&document.unique_id, expression, false),
        );
    }
}
