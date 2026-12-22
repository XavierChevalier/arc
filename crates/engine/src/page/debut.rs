//! The first moments of a page.
//!
//! Our scripts must be in place before its first document, but Chromium only takes them once the
//! page has shown something. It shows an empty document first, which nobody hears about.

use super::{Life, Page};
use crate::devtools::{Command, Session};
use crate::locks::lock;
use crate::tasks::{later_on_ui_thread, on_ui_thread};
use cef::{CefString, ImplFrame};
use serde_json::json;
use std::sync::Arc;
use std::time::Duration;

pub(crate) const EMPTY: &str = "about:blank";
/// A page without our scripts is better than none.
const PATIENCE: Duration = Duration::from_secs(2);

#[derive(Debug, Default)]
pub(crate) enum Debut {
    /// The empty document is on its way; the page goes there next.
    Blank { next: String },
    /// The page left for its first address. The empty document is still in its history.
    Leaving,
    #[default]
    Over,
}

impl Page {
    /// Prepares the page, then shows `address`.
    pub(crate) fn enter(&self, address: &str) {
        let Some(frame) = self.main_frame() else {
            return;
        };
        *lock(&self.debut) = Debut::Blank {
            next: address.to_owned(),
        };
        frame.load_url(Some(&CefString::from(EMPTY)));
    }

    /// Whether the page only shows the empty document nobody asked for.
    pub(crate) fn is_getting_ready(&self) -> bool {
        matches!(*lock(&self.debut), Debut::Blank { .. })
    }

    /// Whether going back leads to the empty document.
    pub(crate) fn is_newly_arrived(&self) -> bool {
        matches!(*lock(&self.debut), Debut::Leaving)
    }

    /// Makes the first document of a page opened by another one wait for our scripts.
    pub(crate) fn wait_for_tools(self: &Arc<Self>) {
        self.threshold.shut();
        let page = Arc::clone(self);
        // Chromium is still building the page: it would only answer after the first document.
        on_ui_thread(move || {
            page.connect_tools();
            let last = Command::new("Runtime.evaluate", json!({ "expression": "0" }));
            page.ask(&Session::Page, &last, |page, _| page.threshold.open());
        });
        let page = Arc::clone(self);
        later_on_ui_thread(PATIENCE, move || page.threshold.open());
    }

    /// The empty document is there. Orders are carried out one after the other, so the answer to
    /// this one tells that our scripts are in place.
    pub(crate) fn finish_getting_ready(self: &Arc<Self>) {
        let last = Command::new("Runtime.evaluate", json!({ "expression": "0" }));
        self.ask(&Session::Page, &last, |page, _| page.set_off());
    }

    fn set_off(self: &Arc<Self>) {
        let next = {
            let mut debut = lock(&self.debut);
            let Debut::Blank { next } = &mut *debut else {
                return;
            };
            let next = std::mem::take(next);
            *debut = Debut::Leaving;
            next
        };
        if self.life() != Life::Opening {
            return;
        }
        self.set_life(Life::Open);
        self.navigate(&next);
        let waiting = std::mem::take(&mut *lock(&self.waiting));
        for request in waiting {
            self.obey(request);
        }
    }

    /// The first address is reached: the history starts here.
    pub(crate) fn arrived(self: &Arc<Self>) {
        if !self.is_newly_arrived() {
            return;
        }
        let page = Arc::clone(self);
        // Chromium refuses while it is still telling us about the new document.
        on_ui_thread(move || {
            let forget = Command::new("Page.resetNavigationHistory", json!({}));
            page.ask(&Session::Page, &forget, |page, reply| {
                if reply.is_ok() {
                    *lock(&page.debut) = Debut::Over;
                }
            });
        });
    }
}
