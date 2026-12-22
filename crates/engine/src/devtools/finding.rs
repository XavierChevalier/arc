//! Words looked for in a page. The search of CEF itself counts the results without ever scrolling
//! to them since Chromium 158. Results are told by `FindHandler` either way.

use super::protocol::Command;
use super::worlds::Session;
use crate::page::Page;
use serde_json::json;
use std::sync::Arc;

impl Page {
    pub(crate) fn find(self: &Arc<Self>, query: &str, forward: bool, next: bool) {
        let command = match (next, forward) {
            (false, _) => Command::new("FindInPage.findFirst", json!({ "query": query })),
            (true, true) => Command::new("FindInPage.findNext", json!({})),
            (true, false) => Command::new("FindInPage.findPrev", json!({})),
        };
        self.tell(&Session::Page, &command);
    }

    pub(crate) fn stop_finding(self: &Arc<Self>) {
        self.tell(&Session::Page, &Command::new("FindInPage.stop", json!({})));
    }
}
