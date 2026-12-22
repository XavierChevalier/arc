//! Creating and presenting Chromium's browsers, always off screen.

use crate::access::Access;
use crate::handlers::PageClient;
use crate::locks::lock;
use crate::page::{Life, Page, Role};
use crate::questions::Topic;
use cef::{
    BrowserSettings, CefString, ImplBrowserHost, ImplFrame, PaintElementType, RequestContext,
    RuntimeStyle, State, WindowInfo, browser_host_create_browser_sync,
};
use solstice_domain::geometry::Size;
use std::sync::Arc;
use std::time::Instant;

const WHITE: u32 = 0xffff_ffff;

/// A window that does not exist.
pub(crate) fn window() -> WindowInfo {
    WindowInfo {
        windowless_rendering_enabled: 1,
        runtime_style: RuntimeStyle::ALLOY,
        ..WindowInfo::default()
    }
}

/// `frame_rate` is the most pictures per second the page has to paint.
pub(crate) fn settings(frame_rate: i32) -> BrowserSettings {
    BrowserSettings {
        windowless_frame_rate: frame_rate,
        // Pages expect to be opaque.
        background_color: WHITE,
        // Pages read the clipboard after asking, like everywhere else.
        javascript_access_clipboard: State::DISABLED,
        javascript_dom_paste: State::DISABLED,
        // Pages may only close the windows they opened.
        javascript_close_windows: State::DISABLED,
        chrome_status_bubble: State::DISABLED,
        chrome_zoom_bubble: State::DISABLED,
        ..BrowserSettings::default()
    }
}

/// Creates the browser of `page`, then shows `address`.
///
/// The browser starts empty so that our scripts are in place before the first document.
pub(crate) fn create(page: &Arc<Page>, context: &mut RequestContext, address: &str) -> bool {
    let mut client = PageClient::new(Arc::clone(page));
    let browser = browser_host_create_browser_sync(
        Some(&window()),
        Some(&mut client),
        None,
        Some(&settings(page.shared.frame_rate())),
        None,
        Some(context),
    );
    if browser.is_none() {
        tracing::error!("Chromium refused to create a page");
        page.closed();
        return false;
    }
    if page.role == Role::Errand {
        page.navigate(address);
    } else {
        page.enter(address);
    }
    true
}

impl Page {
    /// Shows an address chosen by the application.
    pub(crate) fn navigate(&self, address: &str) {
        let Some(frame) = self.main_frame() else {
            return;
        };
        {
            let mut visit = lock(&self.visit);
            visit.wish(Some(address));
            // Only the application asks for this, on behalf of the user.
            visit.touched(Instant::now());
        }
        frame.load_url(Some(&CefString::from(address)));
    }

    /// Gives a new browser everything that was decided before it existed.
    pub(crate) fn apply_view(&self) {
        let Some(host) = self.host() else { return };
        let view = lock(&self.view).clone();
        host.was_resized();
        // It may have changed since the browser was asked for.
        host.set_windowless_frame_rate(self.shared.frame_rate());
        if view.muted {
            host.set_audio_muted(1);
        }
        host.was_hidden(crate::strings::int(!view.visible));
        host.set_focus(crate::strings::int(view.focused));
        self.keep_describing();
    }

    /// Chromium goes back to describing nothing when a page is hidden, and may do so before its
    /// first document as well, without a word. Asking for what it already does costs nothing.
    pub(crate) fn keep_describing(&self) {
        if self.shared.are_described() {
            self.describe(true);
        }
    }

    /// Has the page say to assistive technologies what it shows, or stop.
    pub(crate) fn describe(&self, described: bool) {
        let state = if described {
            State::ENABLED
        } else {
            State::DISABLED
        };
        if let Some(host) = self.host().filter(|_| self.role != Role::Errand) {
            host.set_accessibility_state(state);
        }
        if !described {
            *lock(&self.access) = Access::default();
        }
    }

    /// The document of another site, in the page or in one of its frames, lives in another process,
    /// which does not know that the page has the focus.
    pub(crate) fn apply_focus(&self) {
        let focused = lock(&self.view).focused;
        if let Some(host) = self.host() {
            host.set_focus(crate::strings::int(focused));
        }
    }

    pub(crate) fn resize(&self, size: Size, scale: f32) {
        let (resized, scaled) = lock(&self.view).resize(size, scale);
        let Some(host) = self.host() else { return };
        if scaled {
            host.notify_screen_info_changed();
        }
        if resized || scaled {
            host.was_resized();
        }
    }

    pub(crate) fn set_visible(&self, visible: bool) {
        let changed = std::mem::replace(&mut lock(&self.view).visible, visible) != visible;
        let Some(host) = self.host() else { return };
        if changed {
            host.was_hidden(crate::strings::int(!visible));
            if visible {
                host.invalidate(PaintElementType::VIEW);
                self.keep_describing();
            }
        }
    }

    pub(crate) fn set_focused(&self, focused: bool) {
        lock(&self.view).focused = focused;
        if let Some(host) = self.host() {
            host.set_focus(crate::strings::int(focused));
        }
    }

    pub(crate) fn set_muted(&self, muted: bool) {
        lock(&self.view).muted = muted;
        if let Some(host) = self.host() {
            host.set_audio_muted(crate::strings::int(muted));
        }
    }

    /// Chromium has just given its sound back to the page, as it does for every new document: it
    /// goes by its own settings about sites.
    pub(crate) fn stay_muted(&self) {
        let muted = lock(&self.view).muted;
        if let Some(host) = self.host().filter(|_| muted) {
            host.set_audio_muted(1);
        }
    }

    /// Asks again for a picture nobody was there to receive.
    pub(crate) fn repaint_if_missed(&self) {
        let missed = std::mem::take(&mut lock(&self.view).repaint);
        let Some(host) = self.host().filter(|_| missed) else {
            return;
        };
        host.invalidate(PaintElementType::VIEW);
        if lock(&self.view).popup.is_some() {
            host.invalidate(PaintElementType::POPUP);
        }
    }

    /// Asks the page to close, or closes it if it was already asked.
    pub(crate) fn close(&self) {
        if self.life() == Life::Closing {
            self.close_now();
            return;
        }
        self.set_life(Life::Closing);
        self.dismiss_dialogs();
        if let Some(host) = self.host() {
            host.close_browser(0);
        }
    }

    pub(crate) fn close_now(&self) {
        self.set_life(Life::Closing);
        self.dismiss_dialogs();
        // Not even force closes a page that waits to know whether it may be left.
        let questions = &self.shared.questions;
        if let Some(question) = questions.take_from(self.key, Topic::LeavePage) {
            self.answer_leaving(question, true);
        }
        // The answer may have been enough.
        if let Some(host) = self.host() {
            host.close_browser(1);
        }
    }
}
