//! What the application can ask our script to do.

use super::protocol::{Command, evaluate};
use super::scripts;
use super::worlds::{Document, Session};
use crate::locks::lock;
use crate::page::Page;
use serde_json::Value;
use solstice_application::ports::engine::Secret;
use std::sync::Arc;

impl Page {
    /// Fills the first login form of the page, if the page still belongs to `origin`.
    pub(crate) fn fill_login(self: &Arc<Self>, origin: &str, username: &str, password: &Secret) {
        if lock(&self.visit).secret_origin() != Some(origin) {
            tracing::warn!("the page is no longer on the site of the credential");
            return;
        }
        let documents = self.own_documents(origin);
        self.run_until_done(
            documents,
            scripts::ask("fill", &[username, password.reveal()]),
        );
    }

    /// Presses or releases a key, in its turn among the usual events. False when nobody listens.
    pub(crate) fn strike(&self, key: Value) -> bool {
        let id = lock(&self.tools.state).next();
        let command = Command::new("Input.dispatchKeyEvent", key);
        self.transmit(&command.encode(id, &Session::Page))
    }

    pub(crate) fn toggle_playback(self: &Arc<Self>) {
        let documents = {
            let state = lock(&self.tools.state);
            let main = state.playback.main_document();
            let mut documents: Vec<Document> = state.worlds.all().cloned().collect();
            // The document that plays first, then the others from the page down to its frames.
            documents.sort_by_key(|document| Some(document.unique_id.as_str()) != main);
            documents
        };
        self.run_until_done(documents, scripts::ask("togglePlayback", &[]));
    }

    pub(crate) fn start_picking(self: &Arc<Self>) {
        self.in_top_document("startPicking");
    }

    pub(crate) fn stop_picking(self: &Arc<Self>) {
        self.in_top_document("stopPicking");
    }

    /// To do before a picture, for [`Self::show_bars`].
    pub(crate) fn note_bars(self: &Arc<Self>) {
        self.in_every_document(&scripts::ask("noteBars", &[]));
    }

    /// Has the scroll bars return after a picture.
    pub(crate) fn show_bars(self: &Arc<Self>) {
        self.in_every_document(&scripts::ask("showBars", &[]));
    }

    fn in_top_document(self: &Arc<Self>, method: &str) {
        self.in_every_document(&format!("if (self === top) {}", scripts::ask(method, &[])));
    }

    fn in_every_document(self: &Arc<Self>, expression: &str) {
        let documents: Vec<Document> = lock(&self.tools.state).worlds.all().cloned().collect();
        for document in documents {
            self.run(&document, expression);
        }
    }

    fn own_documents(&self, origin: &str) -> Vec<Document> {
        lock(&self.tools.state)
            .worlds
            .of_page(origin)
            .cloned()
            .collect()
    }

    /// Tries each document in turn until one answers `true`.
    fn run_until_done(self: &Arc<Self>, mut documents: Vec<Document>, expression: String) {
        if documents.is_empty() {
            return;
        }
        let document = documents.remove(0);
        let command = evaluate(&document.unique_id, &expression, true);
        self.ask(&document.session, &command, move |page, reply| {
            let done = reply.is_ok_and(|reply| reply["result"]["value"] == Value::Bool(true));
            if !done {
                page.run_until_done(documents, expression);
            }
        });
    }
}
