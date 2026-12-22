use super::network::Network;
use crate::devtools::FRONT_END;
use crate::locks::lock;
use crate::mapping::address::{Verdict, judge, shows_a_document, site_origin};
use crate::mapping::certificate::{error_name, fingerprint, unix_seconds};
use crate::page::{Debut, Page, Role};
use crate::questions::Question;
use crate::strings::{int, non_empty, owned, string};
use cef::{
    AuthCallback, Browser, Callback, CefString, Errorcode, Frame, ImplBinaryValue, ImplFrame,
    ImplRequest, ImplRequestHandler, ImplSslinfo, ImplX509CertPrincipal, ImplX509Certificate,
    Request, RequestHandler, ResourceRequestHandler, Sslinfo, TerminationStatus,
    WindowOpenDisposition, WrapRequestHandler, X509CertPrincipal, X509Certificate, rc::Rc,
    wrap_request_handler,
};
use solstice_application::ports::engine::{CertificateSummary, EngineEvent};
use std::os::raw::c_int;
use std::sync::Arc;

wrap_request_handler! {
    pub(crate) struct Navigation {
        page: Arc<Page>,
    }

    impl RequestHandler {
        /// Returning 1 cancels the navigation.
        fn on_before_browse(
            &self,
            _browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            request: Option<&mut Request>,
            _user_gesture: c_int,
            is_redirect: c_int,
        ) -> c_int {
            let (Some(frame), Some(request)) = (frame, request) else { return 0 };
            let main = frame.is_main() == 1;
            let step = Step { main, redirected: is_redirect == 1 };
            let address = owned(&request.url());
            // A document inside a page has a frame of its own around the viewer.
            let is_whole = frame.parent().is_some_and(|parent| parent.is_main() == 1);
            if is_whole && shows_a_document(&address) {
                lock(&self.page.visit).replaced();
            }
            int(!self.page.may_navigate(step, &address))
        }

        fn on_open_urlfrom_tab(
            &self,
            _browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            target_url: Option<&CefString>,
            target_disposition: WindowOpenDisposition,
            user_gesture: c_int,
        ) -> c_int {
            if target_disposition == WindowOpenDisposition::CURRENT_TAB {
                return 0;
            }
            // Links opened this way have no link to their opener, so nothing has to be kept.
            let opener = frame.and_then(|frame| site_origin(&owned(&frame.url())));
            let address = string(target_url);
            let popup =
                self.page.open_elsewhere(&address, opener, target_disposition, user_gesture == 1);
            drop(popup);
            1
        }

        fn resource_request_handler(
            &self,
            _browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            request: Option<&mut Request>,
            is_navigation: c_int,
            _is_download: c_int,
            request_initiator: Option<&CefString>,
            _disable_default_handling: Option<&mut c_int>,
        ) -> Option<ResourceRequestHandler> {
            if let (1, Some(request)) = (is_navigation, request) {
                self.page.leaves(&owned(&request.url()), &string(request_initiator));
            }
            Some(Network::new(self.page.shared.clone(), Some(self.page.clone())))
        }

        fn auth_credentials(
            &self,
            _browser: Option<&mut Browser>,
            origin_url: Option<&CefString>,
            is_proxy: c_int,
            host: Option<&CefString>,
            port: c_int,
            realm: Option<&CefString>,
            _scheme: Option<&CefString>,
            callback: Option<&mut AuthCallback>,
        ) -> c_int {
            let Some(callback) = callback else { return 0 };
            let question = Question::Authentication(callback.clone());
            let request = self.page.shared.questions.ask(self.page.key, question);
            let host = format!("{}:{port}", string(host));
            let realm = string(realm);
            let url = string(origin_url);
            let embedded = !lock(&self.page.requests).is_document(&url);
            self.page.report(move |tab| EngineEvent::AuthenticationAsked {
                request,
                tab,
                url,
                embedded,
                host,
                realm,
                proxy: is_proxy == 1,
            });
            1
        }

        fn on_certificate_error(
            &self,
            _browser: Option<&mut Browser>,
            cert_error: Errorcode,
            request_url: Option<&CefString>,
            ssl_info: Option<&mut Sslinfo>,
            callback: Option<&mut Callback>,
        ) -> c_int {
            let Some(callback) = callback else { return 0 };
            let question = Question::Certificate(callback.clone());
            let request = self.page.shared.questions.ask(self.page.key, question);
            let url = string(request_url);
            let name = error_name(cert_error.get_raw());
            let certificate =
                ssl_info.and_then(|info| info.x509_certificate()).map(|found| summary(&found));
            self.page.report(move |tab| EngineEvent::CertificateRejected {
                request,
                tab,
                url,
                name,
                certificate,
            });
            1
        }

        fn on_render_process_terminated(
            &self,
            _browser: Option<&mut Browser>,
            _status: TerminationStatus,
            _error_code: c_int,
            _error_string: Option<&CefString>,
        ) {
            *lock(&self.page.debut) = Debut::Over;
            self.page.report(|tab| EngineEvent::Crashed { tab });
        }
    }
}

/// How a navigation starts.
#[derive(Clone, Copy)]
struct Step {
    /// It replaces the page rather than one of its frames.
    main: bool,
    /// A server answered with another address.
    redirected: bool,
}

impl Page {
    fn may_navigate(self: &Arc<Self>, step: Step, address: &str) -> bool {
        let main = step.main;
        match self.role {
            Role::Content => {}
            // The front end has a hold on another page: nothing may take its place.
            Role::DevTools => return !main || address.starts_with(FRONT_END),
            Role::Errand => return true,
        }
        let from = {
            let mut visit = lock(&self.visit);
            // The application may go anywhere, a page may not.
            if main && visit.was_wished(address) {
                visit.started();
                return true;
            }
            visit.address().to_owned()
        };
        if !main && shows_a_document(address) {
            return true;
        }
        match judge(&from, address) {
            Verdict::Allowed => {
                if main {
                    lock(&self.visit).started();
                }
                true
            }
            Verdict::Refused => false,
            // The server that sends elsewhere is the one that asks. Nothing else tells about it.
            Verdict::External if step.redirected => {
                let server = main.then(|| lock(&self.requests).latest().to_owned());
                self.leave_to_system(address, server.as_deref().and_then(site_origin));
                false
            }
            // It goes no further than `leaves`, which knows who started it: here, a link of a
            // frame that targets the whole page looks like one of the page.
            Verdict::External => true,
        }
    }

    /// The document of `initiator` leads to `address`.
    fn leaves(&self, address: &str, initiator: &str) {
        if self.role == Role::Content && judge("", address) == Verdict::External {
            self.leave_to_system(address, site_origin(initiator));
        }
    }
}

fn summary(certificate: &X509Certificate) -> CertificateSummary {
    CertificateSummary {
        subject: certificate
            .subject()
            .map(|name| principal(&name))
            .unwrap_or_default(),
        issuer: certificate
            .issuer()
            .map(|name| principal(&name))
            .unwrap_or_default(),
        valid_until: unix_seconds(certificate.valid_expiry().val),
        fingerprint: certificate
            .derencoded()
            .map(|encoded| {
                let mut bytes = vec![0; encoded.size()];
                encoded.data(Some(&mut bytes), 0);
                fingerprint(&bytes)
            })
            .unwrap_or_default(),
    }
}

fn principal(name: &X509CertPrincipal) -> String {
    non_empty(owned(&name.common_name())).unwrap_or_else(|| owned(&name.display_name()))
}
