//! Every request of a page, on Chromium's network thread.

use crate::filter::{FilterRequest, Judgement, Policy, ResourceKind};
use crate::locks::lock;
use crate::mapping::address::{Verdict, judge};
use crate::page::{Page, Role, Shared};
use crate::strings::owned;
use cef::{
    Browser, Callback, CefString, Frame, ImplRequest, ImplRequestContextHandler,
    ImplResourceRequestHandler, Request, RequestContext, RequestContextHandler, ResourceHandler,
    ResourceRequestHandler, ResourceType, ReturnValue, WrapRequestContextHandler,
    WrapResourceRequestHandler, rc::Rc, wrap_request_context_handler,
    wrap_resource_request_handler,
};
use solstice_application::ports::engine::EngineEvent;
use std::os::raw::c_int;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

wrap_resource_request_handler! {
    pub(crate) struct Network {
        shared: Arc<Shared>,
        // Service workers make requests without a page.
        page: Option<Arc<Page>>,
    }

    impl ResourceRequestHandler {
        fn on_before_resource_load(
            &self,
            _browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            request: Option<&mut Request>,
            callback: Option<&mut Callback>,
        ) -> ReturnValue {
            let Some(request) = request else { return ReturnValue::CONTINUE };
            let page = self.page.as_deref().filter(|page| page.role == Role::Content);
            let answer = examine(&self.shared.policy(), page, request);
            let first = request.resource_type() == ResourceType::MAIN_FRAME;
            if first && page.is_some_and(|page| page.threshold.holds(callback)) {
                return ReturnValue::CONTINUE_ASYNC;
            }
            answer
        }

        fn resource_handler(
            &self,
            _browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            request: Option<&mut Request>,
        ) -> Option<ResourceHandler> {
            let leaflet = self.page.as_ref()?.leaflet.get()?;
            let first = request?.resource_type() == ResourceType::MAIN_FRAME;
            first.then(|| super::content::serve(leaflet.content()))
        }

        /// Never lets Chromium start another application: the user is asked first.
        fn on_protocol_execution(
            &self,
            _browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            request: Option<&mut Request>,
            allow_os_execution: Option<&mut c_int>,
        ) {
            if let Some(allow) = allow_os_execution {
                *allow = 0;
            }
            if let (Some(page), Some(request)) = (&self.page, request) {
                page.leave_to_system(&owned(&request.url()), None);
            }
        }
    }
}

wrap_request_context_handler! {
    // Storage of a profile, shared by its pages.
    pub(crate) struct StorageEvents {
        shared: Arc<Shared>,
        ready: Arc<AtomicBool>,
    }

    impl RequestContextHandler {
        fn on_request_context_initialized(&self, request_context: Option<&mut RequestContext>) {
            if let Some(context) = request_context {
                crate::engine::storage::apply_preferences(context, &self.shared.policy().wishes);
            }
            self.ready.store(true, Ordering::Relaxed);
        }

        /// Only asked for requests that no page can answer for.
        fn resource_request_handler(
            &self,
            _browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            _request: Option<&mut Request>,
            _is_navigation: c_int,
            _is_download: c_int,
            _request_initiator: Option<&CefString>,
            _disable_default_handling: Option<&mut c_int>,
        ) -> Option<ResourceRequestHandler> {
            Some(Network::new(self.shared.clone(), None))
        }
    }
}

fn examine(policy: &Policy, page: Option<&Page>, request: &Request) -> ReturnValue {
    let url = owned(&request.url());
    if !(url.starts_with("http") || url.starts_with("ws")) {
        // For another application: `Navigation` told that the page leads there. Going on would
        // replace the page by an error.
        return match judge("", &url) {
            Verdict::External if page.is_some() => ReturnValue::CANCEL,
            _ => ReturnValue::CONTINUE,
        };
    }
    for (name, value) in policy.signals() {
        request.set_header_by_name(Some(&(*name).into()), Some(&(*value).into()), 1);
    }
    let resource = request.resource_type();
    if resource == ResourceType::MAIN_FRAME {
        // The page the user asked for is never blocked.
        if let Some(page) = page {
            lock(&page.requests).document_requested(&url);
        }
        return ReturnValue::CONTINUE;
    }
    let site = owned(&request.first_party_for_cookies());
    let document = page.map_or_else(
        || owned(&request.referrer_url()),
        |page| lock(&page.requests).document(&site).to_owned(),
    );
    let method = owned(&request.method());
    let kind = kind(resource, &url);
    match policy.judge(&FilterRequest {
        url: &url,
        document: &document,
        method: &method,
        kind,
    }) {
        Judgement::Allow => ReturnValue::CONTINUE,
        Judgement::Block => {
            if let Some(page) = page {
                let count = lock(&page.requests).blocked(&site);
                if let Some(count) = count {
                    page.report(move |tab| EngineEvent::RequestBlocked { tab, count });
                }
            }
            ReturnValue::CANCEL
        }
        Judgement::Rewrite(address) => {
            request.set_url(Some(&address.as_str().into()));
            ReturnValue::CONTINUE
        }
    }
}

fn kind(resource: ResourceType, url: &str) -> ResourceKind {
    match resource {
        _ if url.starts_with("ws") => ResourceKind::WebSocket,
        ResourceType::SUB_FRAME | ResourceType::NAVIGATION_PRELOAD_SUB_FRAME => ResourceKind::Frame,
        ResourceType::STYLESHEET => ResourceKind::Stylesheet,
        ResourceType::SCRIPT
        | ResourceType::WORKER
        | ResourceType::SHARED_WORKER
        | ResourceType::SERVICE_WORKER => ResourceKind::Script,
        ResourceType::IMAGE | ResourceType::FAVICON => ResourceKind::Image,
        ResourceType::FONT_RESOURCE => ResourceKind::Font,
        ResourceType::MEDIA => ResourceKind::Media,
        ResourceType::OBJECT | ResourceType::PLUGIN_RESOURCE => ResourceKind::Object,
        ResourceType::XHR => ResourceKind::Fetch,
        ResourceType::PING | ResourceType::CSP_REPORT => ResourceKind::Ping,
        _ => ResourceKind::Other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn workers_are_filtered_as_scripts() {
        for worker in [
            ResourceType::WORKER,
            ResourceType::SHARED_WORKER,
            ResourceType::SERVICE_WORKER,
        ] {
            assert_eq!(kind(worker, "https://a.example/w.js"), ResourceKind::Script);
        }
    }

    #[test]
    fn a_web_socket_is_recognised_by_its_address() {
        assert_eq!(
            kind(ResourceType::SUB_RESOURCE, "wss://a.example/"),
            ResourceKind::WebSocket
        );
        assert_eq!(
            kind(ResourceType::SUB_RESOURCE, "https://a.example/"),
            ResourceKind::Other
        );
    }
}
