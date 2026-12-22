//! A frame that prints itself.
//!
//! Chromium only lays out whole pages, so a copy of the frame becomes a page of its own, out of
//! sight. It is served under the address of its site: what it refers to loads as in the frame.

use super::{CefEngine, Task};
use crate::locks::lock;
use crate::page::{Life, Page, Role};
use crate::tasks::later_on_ui_thread;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// Something the copy refers to may never come. It is printed without it.
const PATIENCE: Duration = Duration::from_secs(10);
/// Stands for documents without a site. Nothing is ever asked of it.
const NOWHERE: &str = "https://leaflet.invalid";

pub(crate) struct Leaflet {
    /// The page the frame belongs to.
    sender: Arc<Page>,
    address: String,
    content: Arc<[u8]>,
    laid_out: AtomicBool,
    delivered: AtomicBool,
}

impl Leaflet {
    fn new(sender: Arc<Page>, origin: &str, html: String) -> Self {
        Self {
            sender,
            address: address(origin),
            content: Arc::from(html.into_bytes()),
            laid_out: AtomicBool::new(false),
            delivered: AtomicBool::new(false),
        }
    }

    pub(crate) fn content(&self) -> Arc<[u8]> {
        Arc::clone(&self.content)
    }

    pub(crate) fn sender(&self) -> &Arc<Page> {
        &self.sender
    }
}

fn address(origin: &str) -> String {
    let has_site = origin
        .split_once("://")
        .is_some_and(|(_, host)| !host.is_empty());
    format!("{}/", if has_site { origin } else { NOWHERE })
}

impl Page {
    /// A frame of this page called `print()`.
    pub(crate) fn sends_leaflet(self: &Arc<Self>, origin: &str, html: String) {
        if !self.takes_up_paperwork() {
            return;
        }
        let leaflet = Leaflet::new(Arc::clone(self), origin, html);
        lock(&self.shared.leaflets).push(leaflet);
        self.shared.outbox.request_collection();
    }

    /// Everything the leaflet refers to is there, or will not come.
    pub(crate) fn lays_out_leaflet(self: &Arc<Self>) {
        let Some(leaflet) = self.leaflet.get() else {
            return;
        };
        if !leaflet.laid_out.swap(true, Ordering::Relaxed) {
            self.print();
        }
    }

    /// The leaflet is on paper, or never will be.
    pub(crate) fn delivers_leaflet(&self) {
        let Some(leaflet) = self.leaflet.get() else {
            return;
        };
        if !leaflet.delivered.swap(true, Ordering::Relaxed) {
            leaflet.sender.layout_done();
            // Not closed from inside Chromium's own callback: the next turn takes care of it.
            if self.browser().is_some() {
                self.set_life(Life::Lingering);
                self.shared.outbox.request_collection();
            }
        }
    }
}

impl CefEngine {
    /// Gives each leaflet its page.
    pub(super) fn open_leaflets(&mut self) {
        let leaflets = std::mem::take(&mut *lock(&self.shared.leaflets));
        for leaflet in leaflets {
            let page = Page::new(&self.shared, Role::Errand, leaflet.sender.storage, None);
            let address = leaflet.address.clone();
            if page.leaflet.set(leaflet).is_err() {
                continue;
            }
            self.others.push(Arc::clone(&page));
            let late = Arc::clone(&page);
            later_on_ui_thread(PATIENCE, move || late.lays_out_leaflet());
            self.begin(page, Task::Show(address));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_leaflet_has_the_address_of_its_site() {
        assert_eq!(address("https://shop.example"), "https://shop.example/");
        assert_eq!(address("http://127.0.0.1:80"), "http://127.0.0.1:80/");
    }

    #[test]
    fn a_leaflet_without_a_site_is_from_nowhere() {
        for origin in ["", "null", "://", "file://"] {
            assert_eq!(address(origin), "https://leaflet.invalid/");
        }
    }
}
