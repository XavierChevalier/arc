use super::PageClient;
use crate::engine::browser::{settings, window};
use crate::locks::lock;
use crate::mapping::address::{Verdict, judge, site_origin};
use crate::mapping::disposition::{Opening, opening};
use crate::page::{EMPTY, Life, Page, Role};
use crate::strings::{owned, string};
use cef::{
    Browser, BrowserSettings, CefString, Client, DictionaryValue, Frame, ImplBrowserHost,
    ImplFrame, ImplLifeSpanHandler, LifeSpanHandler, PopupFeatures, WindowInfo,
    WindowOpenDisposition, WrapLifeSpanHandler, rc::Rc, wrap_life_span_handler,
};
use solstice_application::ports::engine::EngineEvent;
use std::os::raw::c_int;
use std::sync::Arc;
use std::time::Instant;

wrap_life_span_handler! {
    pub(crate) struct LifeSpan {
        page: Arc<Page>,
    }

    impl LifeSpanHandler {
        /// Returning 1 forbids the window. When the page has to stay linked to the new one, it is
        /// created off screen and waits for the application to give it a place.
        fn on_before_popup(
            &self,
            _browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            _popup_id: c_int,
            target_url: Option<&CefString>,
            _target_frame_name: Option<&CefString>,
            target_disposition: WindowOpenDisposition,
            user_gesture: c_int,
            _popup_features: Option<&PopupFeatures>,
            window_info: Option<&mut WindowInfo>,
            client: Option<&mut Option<Client>>,
            browser_settings: Option<&mut BrowserSettings>,
            _extra_info: Option<&mut Option<DictionaryValue>>,
            _no_javascript_access: Option<&mut c_int>,
        ) -> c_int {
            let address = string(target_url);
            let address = if address.is_empty() { EMPTY.to_owned() } else { address };
            let opener = frame.and_then(|frame| site_origin(&owned(&frame.url())));
            let allowed =
                self.page.open_elsewhere(&address, opener, target_disposition, user_gesture == 1);
            if let (Some(popup), Some(info), Some(new_client), Some(new_settings)) =
                (allowed, window_info, client, browser_settings)
            {
                *info = window();
                *new_settings = settings(self.page.shared.frame_rate());
                *new_client = Some(PageClient::new(popup.clone()));
                if address != EMPTY {
                    lock(&popup.visit).awaits();
                }
                self.page.shared.popups.hold(popup, &address, Instant::now());
                return 0;
            }
            1
        }

        fn on_after_created(&self, browser: Option<&mut Browser>) {
            if let Some(browser) = browser {
                self.page.opened(browser.clone());
                if self.page.is_popup() {
                    self.page.wait_for_tools();
                } else {
                    self.page.connect_tools();
                }
                self.page.apply_view();
            }
        }

        /// Returning 1 keeps the page. One that wants to close itself only says so: its tab
        /// belongs to the user.
        fn do_close(&self, _browser: Option<&mut Browser>) -> c_int {
            if self.page.life() == Life::Open {
                self.page.asks_to_close();
                return 1;
            }
            if self.page.shared.transfers.uses(self.page.key) {
                self.page.linger();
                return 1;
            }
            self.page.tools.disconnect();
            0
        }

        fn on_before_close(&self, _browser: Option<&mut Browser>) {
            self.page.forget_permissions();
            self.page.closed();
        }
    }
}

impl Page {
    /// The page, or its frame of the site `opener`, wants something opened outside of itself.
    /// Returns the page to link it to, if the opener needs to keep a hand on it.
    pub(super) fn open_elsewhere(
        self: &Arc<Self>,
        address: &str,
        opener: Option<String>,
        wanted: WindowOpenDisposition,
        user_gesture: bool,
    ) -> Option<Arc<Self>> {
        let from = lock(&self.visit).address().to_owned();
        match judge(&from, address) {
            Verdict::Refused => return None,
            Verdict::External => {
                self.leave_to_system(address, opener);
                return None;
            }
            Verdict::Allowed => {}
        }
        let disposition = match opening(wanted) {
            Opening::Elsewhere(disposition) => disposition,
            Opening::Download => {
                if let Some(host) = self.host() {
                    host.start_download(Some(&address.into()));
                }
                return None;
            }
            Opening::SamePage | Opening::Nothing => return None,
        };
        let url = address.to_owned();
        self.report(move |opener| EngineEvent::OpenRequested {
            opener,
            url,
            disposition,
            user_gesture,
        });
        // Without a gesture this is most likely an advertisement: nothing is loaded for it
        // unless the application decides to open it.
        let linked = user_gesture && self.role == Role::Content && self.shared.popups.has_room();
        linked.then(|| {
            let popup = Self::new(&self.shared, Role::Content, self.storage, None);
            let view = lock(&self.view).clone();
            let mut popup_view = lock(&popup.view);
            popup_view.size = view.size;
            popup_view.scale = view.scale;
            popup_view.dark = view.dark;
            drop(popup_view);
            popup
        })
    }

    /// Chromium drops the downloads of a page with it, so it stays until they are finished, empty
    /// and out of sight.
    fn linger(&self) {
        self.set_life(Life::Lingering);
        self.set_visible(false);
        self.set_muted(true);
        self.navigate(EMPTY);
        self.mute_reports();
    }

    /// Another application understands this address; the user is asked first. `origin` is the site
    /// that leads there, if it is known.
    pub(super) fn leave_to_system(&self, address: &str, origin: Option<String>) {
        let url = address.to_owned();
        let user_gesture = lock(&self.visit).was_touched_lately(Instant::now());
        self.report(move |tab| EngineEvent::ExternalProtocol {
            tab,
            url,
            origin,
            user_gesture,
        });
    }
}
