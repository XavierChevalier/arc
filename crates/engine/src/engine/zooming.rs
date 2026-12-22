//! How large pages are shown. The application decides, site by site; when the user turns the wheel
//! with Control, Chromium decides by itself, and tells nobody.

use crate::locks::lock;
use crate::mapping::zoom::{factor, level};
use crate::page::Page;
use cef::ImplBrowserHost;
use solstice_application::ports::engine::EngineEvent;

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
        lock(&self.view).zoom_level = wanted;
        if differ(host.zoom_level(), wanted) {
            host.set_zoom_level(wanted);
        }
    }

    /// The wheel turns with Control. The page hears about it first, and may keep it to itself: only
    /// the level tells, later, whether Chromium zoomed.
    pub(crate) fn watch_zoom(&self) {
        lock(&self.view).wheel_zooms = true;
    }

    pub(crate) fn report_zoom(&self) {
        let (is_watched, told) = {
            let view = lock(&self.view);
            (view.wheel_zooms, view.zoom_level)
        };
        if !is_watched || !lock(&self.visit).shows_the_site() {
            return;
        }
        let Some(host) = self.host() else { return };
        let now = host.zoom_level();
        if differ(now, told) {
            lock(&self.view).zoom_level = now;
            let factor = factor(now);
            self.report(move |tab| EngineEvent::ZoomChanged { tab, factor });
        }
    }
}
