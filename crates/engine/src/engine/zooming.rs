//! How large pages are shown. The application decides, site by site.

use crate::locks::lock;
use crate::mapping::zoom::level;
use crate::page::Page;
use cef::ImplBrowserHost;

/// Levels that are not further apart are the same one, calculated twice.
const PRECISION: f64 = 1e-6;

fn differ(one: f64, other: f64) -> bool {
    (one - other).abs() > PRECISION
}

impl Page {
    /// Shows the page as large as its site. Chromium has a memory of its own, which goes from one
    /// run to the next and does not know what the application forgot.
    pub(crate) fn apply_zoom(&self) {
        let address = lock(&self.visit).address().to_owned();
        let Some(host) = self.host().filter(|_| !address.is_empty()) else {
            return;
        };
        let profile = self.storage.profile();
        let wanted = level(self.shared.zoom(profile, &self.known_as(&address)));
        if differ(host.zoom_level(), wanted) {
            host.set_zoom_level(wanted);
        }
    }
}
