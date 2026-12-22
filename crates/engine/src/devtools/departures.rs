//! Keeping a page on its site: links that lead elsewhere are offered to the application.

use super::scripts;
use super::worlds::Document;
use crate::locks::lock;
use crate::mapping::address::{Verdict, judge};
use crate::page::Page;
use solstice_application::ports::engine::EngineEvent;
use solstice_domain::page::Disposition;
use std::sync::Arc;
use std::time::Instant;

impl Page {
    /// `None` lets the page go anywhere.
    pub(crate) fn keep_on_site(self: &Arc<Self>, site: Option<String>) {
        let documents: Vec<Document> = {
            let mut state = lock(&self.tools.state);
            state.site = site.map(|site| site.to_ascii_lowercase());
            state.worlds.all().cloned().collect()
        };
        for document in documents {
            self.tell_site(&document);
        }
    }

    pub(super) fn tell_site(self: &Arc<Self>, document: &Document) {
        let site = lock(&self.tools.state).site.clone();
        self.run(
            document,
            &scripts::ask("keepOnSite", &[site.as_deref().unwrap_or_default()]),
        );
    }

    /// The user followed a link out of the site. The page stays, so somebody has to show `url`.
    pub(super) fn departs(&self, url: String) {
        let from = lock(&self.visit).address().to_owned();
        if judge(&from, &url) != Verdict::Allowed {
            return;
        }
        // A script cannot forge a click for the agent, but whoever takes a renderer over can.
        let user_gesture = lock(&self.visit).was_touched_lately(Instant::now());
        self.report(move |opener| EngineEvent::OpenRequested {
            opener,
            url,
            disposition: Disposition::Preview,
            user_gesture,
        });
    }
}
