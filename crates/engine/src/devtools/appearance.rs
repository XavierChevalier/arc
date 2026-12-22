//! The colour scheme a page is asked to follow, like a system in dark mode would.

use super::protocol::Command;
use super::worlds::Session;
use crate::locks::lock;
use crate::page::Page;
use serde_json::json;
use std::sync::Arc;

impl Page {
    /// Takes effect at the next turn. A page that comes from another one already looks like it,
    /// and must not blink while the application makes it its own.
    pub(crate) fn set_color_scheme(&self, dark: bool) {
        lock(&self.view).dark = dark;
        self.shared.outbox.request_collection();
    }

    /// Tells the page when its scheme changed.
    pub(crate) fn refresh_color_scheme(self: &Arc<Self>) {
        let dark = lock(&self.view).dark;
        if std::mem::replace(&mut lock(&self.tools.state).dark, dark) != dark {
            self.tell_color_scheme();
        }
    }

    /// Chromium remembers it for the documents to come, and passes it on to the frames, those of
    /// other processes included.
    pub(super) fn tell_color_scheme(self: &Arc<Self>) {
        let scheme = if lock(&self.tools.state).dark {
            "dark"
        } else {
            "light"
        };
        let feature = json!({ "name": "prefers-color-scheme", "value": scheme });
        self.tell(
            &Session::Page,
            &Command::new(
                "Emulation.setEmulatedMedia",
                json!({ "features": [feature] }),
            ),
        );
    }
}
