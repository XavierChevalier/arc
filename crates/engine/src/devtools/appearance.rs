//! The colour scheme a page is asked to follow, like a system in dark mode would.

use super::protocol::Command;
use super::worlds::Session;
use crate::locks::lock;
use crate::page::{Page, Role};
use serde_json::json;
use std::sync::Arc;

impl Page {
    /// Takes effect at the next turn. A page that comes from another one already looks like it,
    /// and must not blink while the application makes it its own.
    pub(crate) fn set_color_scheme(&self, dark: bool) {
        lock(&self.view).dark = dark;
        self.shared.outbox.request_collection();
    }

    /// Tells every document of the page when its scheme changed.
    pub(crate) fn refresh_color_scheme(self: &Arc<Self>) {
        let dark = lock(&self.view).dark;
        let sessions: Vec<Session> = {
            let mut state = lock(&self.tools.state);
            if state.dark == dark {
                return;
            }
            state.dark = dark;
            match self.role {
                Role::Content => state.sessions().cloned().collect(),
                Role::DevTools | Role::Errand => vec![Session::Page],
            }
        };
        for session in sessions {
            self.tell_color_scheme(&session);
        }
    }

    /// Chromium remembers it for the documents to come.
    pub(super) fn tell_color_scheme(self: &Arc<Self>, session: &Session) {
        let scheme = if lock(&self.tools.state).dark {
            "dark"
        } else {
            "light"
        };
        let feature = json!({ "name": "prefers-color-scheme", "value": scheme });
        self.tell(
            session,
            &Command::new(
                "Emulation.setEmulatedMedia",
                json!({ "features": [feature] }),
            ),
        );
    }
}
