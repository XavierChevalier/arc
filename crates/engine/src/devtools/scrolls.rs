//! What was scrolled in a page, which only our script tells.

use super::protocol::Command;
use super::scripts;
use super::worlds::{Document, Session};
use crate::locks::lock;
use crate::page::Page;
use accesskit::Vec2;
use serde_json::json;
use std::sync::Arc;

impl Page {
    /// Follows what is there. What comes later is followed as it comes.
    pub(crate) fn follow_scrolls(self: &Arc<Self>) {
        let documents: Vec<Document> = {
            let state = lock(&self.tools.state);
            state.worlds.all().cloned().collect()
        };
        for document in documents {
            self.follow_scrolls_of(&document);
        }
    }

    pub(super) fn follow_scrolls_of(self: &Arc<Self>, document: &Document) {
        if self.shared.are_described() {
            self.run(document, &scripts::ask("followScrolls", &[]));
        }
    }

    /// Something in the document went that far, in pixels of the screen. Our script knows what.
    pub(super) fn scrolled(self: &Arc<Self>, document: &Document, x: i32, y: i32) {
        if !self.shared.are_described() {
            return;
        }
        let (session, to) = (document.session.clone(), Vec2::new(x.into(), y.into()));
        let what = json!({
            "expression": scripts::ask("scrolled", &[]),
            "uniqueContextId": document.unique_id,
            "objectGroup": crate::access::GROUP,
            "silent": true,
        });
        let what = Command::new("Runtime.evaluate", what);
        self.ask(&session.clone(), &what, move |page, reply| {
            let Ok(reply) = reply else { return };
            let which = json!({ "objectId": reply["result"]["objectId"] });
            let which = Command::new("DOM.describeNode", which);
            page.ask(&session.clone(), &which, move |page, reply| {
                let node = reply
                    .ok()
                    .and_then(|it| it["node"]["backendNodeId"].as_i64());
                if let Some(node) = node {
                    lock(&page.access).scroll(session == Session::Page, node, to);
                }
                page.let_go(&session);
            });
        });
    }
}
