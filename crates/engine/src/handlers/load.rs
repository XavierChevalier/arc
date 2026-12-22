use crate::locks::lock;
use crate::mapping::address::devtools_address;
use crate::mapping::security::{Connection, security};
use crate::mapping::zoom;
use crate::page::{EMPTY, Page};
use crate::strings::{owned, string};
use cef::sys::{cef_cert_status_t, cef_ssl_content_status_t};
use cef::{
    Browser, CefString, Errorcode, Frame, ImplBrowserHost, ImplFrame, ImplLoadHandler,
    ImplNavigationEntry, ImplSslstatus, LoadHandler, TransitionType, WrapLoadHandler, rc::Rc,
    wrap_load_handler,
};
use solstice_application::ports::engine::EngineEvent;
use std::os::raw::c_int;
use std::sync::Arc;
use std::time::Instant;

/// A navigation that was replaced, stopped, or that became a download. Not a failure.
const ABORTED: i32 = -3;
const SOURCE: &str = "view-source:";

wrap_load_handler! {
    pub(crate) struct Loading {
        page: Arc<Page>,
    }

    impl LoadHandler {
        fn on_loading_state_change(
            &self,
            _browser: Option<&mut Browser>,
            is_loading: c_int,
            can_go_back: c_int,
            can_go_forward: c_int,
        ) {
            let loading = is_loading == 1;
            if self.page.is_getting_ready() {
                if !loading {
                    self.page.finish_getting_ready();
                }
                return;
            }
            let can_go_back = can_go_back == 1 && !self.page.is_newly_arrived();
            let can_go_forward = can_go_forward == 1;
            if !loading {
                self.page.settled();
                self.page.lays_out_leaflet();
            }
            self.page.report(move |tab| EngineEvent::LoadingChanged {
                tab,
                loading,
                can_go_back,
                can_go_forward,
            });
        }

        fn on_load_start(
            &self,
            _browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            _transition_type: TransitionType,
        ) {
            if self.page.is_getting_ready() {
                return;
            }
            let Some(frame) = frame else { return };
            if frame.is_main() == 1 {
                self.page.arrived();
                self.page.document_committed(owned(&frame.url()));
            } else {
                self.page.apply_focus();
            }
        }

        fn on_load_error(
            &self,
            _browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            error_code: Errorcode,
            error_text: Option<&CefString>,
            failed_url: Option<&CefString>,
        ) {
            let code = error_code.get_raw();
            if code == ABORTED || frame.is_none_or(|frame| frame.is_main() != 1) {
                return;
            }
            lock(&self.page.visit).answered();
            let (name, url) = (string(error_text), string(failed_url));
            self.page.report(move |tab| EngineEvent::LoadFailed { tab, code, name, url });
        }
    }
}

impl Page {
    /// A new document replaced the previous one.
    fn document_committed(self: &Arc<Self>, address: String) {
        // Chromium shows its own error page after a failure; ours is drawn by the application.
        if address.is_empty() || address.starts_with("chrome-error:") {
            return;
        }
        let address = if self.shows_source() {
            format!("{SOURCE}{address}")
        } else {
            address
        };
        let address = address.as_str();
        lock(&self.visit).committed(address);
        if address != EMPTY && self.threshold.cross() {
            self.move_scripts_in();
        }
        let blocked = {
            let mut requests = lock(&self.requests);
            requests.committed(address);
            requests.total()
        };
        self.forget_permissions();
        self.apply_zoom();
        self.apply_focus();
        self.keep_describing();
        self.report_address(address, false);
        if blocked > 0 {
            self.report(move |tab| EngineEvent::RequestBlocked {
                tab,
                count: blocked,
            });
        }
    }

    /// Only the navigation entry tells a source from the page it belongs to.
    fn shows_source(&self) -> bool {
        self.host()
            .and_then(|host| host.visible_navigation_entry())
            .is_some_and(|entry| owned(&entry.display_url()).starts_with(SOURCE))
    }

    pub(crate) fn address_changed(self: &Arc<Self>, address: &str) {
        if lock(&self.visit).moved(address) {
            self.report_address(address, true);
        }
    }

    fn settled(self: &Arc<Self>) {
        let let_down = {
            let mut visit = lock(&self.visit);
            visit.settled();
            visit.loaded(Instant::now());
            visit.was_let_down()
        };
        lock(&self.requests).abandoned();
        if let_down {
            // The empty document stays, and belongs to the opener, which may write anything in it.
            // It must not do so under the address of somebody else.
            self.document_committed(EMPTY.to_owned());
        }
    }

    pub(crate) fn report_missing_icon(&self, now: Instant) {
        if lock(&self.visit).has_no_icon(now) {
            self.report(|tab| EngineEvent::FaviconChanged { tab, url: None });
        }
    }

    fn report_address(&self, address: &str, in_page: bool) {
        let security = security(address, self.connection());
        // The developer tools go by the address they were opened with.
        let inspected = self.subject().and_then(|subject| subject.tab());
        let url = inspected.map_or_else(|| address.to_owned(), |tab| devtools_address(tab.0));
        self.report(move |tab| EngineEvent::Navigated {
            tab,
            url,
            in_page,
            security,
        });
    }

    /// Chromium remembers zoom by site; the application thinks in tabs.
    pub(crate) fn apply_zoom(&self) {
        let level = zoom::level(lock(&self.view).zoom);
        let Some(host) = self.host() else { return };
        if (host.zoom_level() - level).abs() > 1e-6 {
            host.set_zoom_level(level);
        }
    }

    fn connection(&self) -> Connection {
        let status = self
            .host()
            .and_then(|host| host.visible_navigation_entry())
            .and_then(|entry| entry.sslstatus());
        let Some(status) = status else {
            return Connection::default();
        };
        let encrypted = status.is_secure_connection() == 1;
        let problems: cef_cert_status_t = status.cert_status().into();
        let content: cef_ssl_content_status_t = status.content_status().into();
        Connection {
            // The connection does not count as secure when the certificate was refused, so look at
            // the certificate first.
            certificate_error: cef::is_cert_status_error(problems.into()) == 1,
            encrypted,
            mixed_content: content != cef_ssl_content_status_t::SSL_CONTENT_NORMAL_CONTENT,
        }
    }
}
