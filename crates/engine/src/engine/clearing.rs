//! Forgetting what sites kept.

use crate::devtools::{Command, Session};
use crate::mapping::address::{belongs_to, host};
use crate::page::{Life, Page};
use crate::strings::int;
use cef::{
    CefString, CefStringList, CompletionCallback, Cookie, CookieVisitor, ImplCompletionCallback,
    ImplCookieManager, ImplCookieVisitor, ImplDictionaryValue, ImplPreferenceManager,
    ImplRequestContext, ImplValue, RequestContext, WrapCompletionCallback, WrapCookieVisitor,
    rc::Rc, value_create, wrap_completion_callback, wrap_cookie_visitor,
};
use serde_json::json;
use solstice_domain::web_address::origin_of;
use std::os::raw::c_int;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Whatever a site can keep. Naming the kinds one by one leaves the list of these sites behind.
const SITE_DATA: &str = "all";
/// Which sites were visited, when and how much, among the permissions of sites. Chromium keeps it
/// to guess which ones matter.
const VISITS: [&str; 2] = [
    "profile.content_settings.exceptions.site_engagement",
    "profile.content_settings.exceptions.media_engagement",
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Clearing {
    /// Every site if there is none.
    pub(crate) origin: Option<String>,
    pub(crate) cookies: bool,
    pub(crate) cache: bool,
}

impl Clearing {
    /// The part that needs no page.
    pub(crate) fn start(&self, context: &RequestContext) {
        for name in VISITS {
            forget_visits(context, name, self.origin.as_deref());
        }
        if self.cache {
            // Chromium cannot forget the cache of one site only. Losing the rest costs time, not
            // data.
            context.clear_http_cache(Some(&mut Done::new()));
        }
        if !self.cookies {
            return;
        }
        context.clear_http_auth_credentials(Some(&mut Done::new()));
        let Some(manager) = context.cookie_manager(None) else {
            return;
        };
        match self.origin.as_deref().map(host) {
            None => {
                manager.delete_cookies(None, None, None);
            }
            Some(Some(host)) => {
                manager.visit_all_cookies(Some(&mut CookiesOf::new(host)));
            }
            Some(None) => tracing::warn!("cannot clear the cookies of an address without a host"),
        }
    }

    /// The rest, which takes a page that has access to the storage. It closes when it is done.
    pub(crate) fn finish(&self, errand: &Arc<Page>, sites: Vec<String>) {
        if !self.cookies || sites.is_empty() {
            errand.close_now();
            return;
        }
        let left = Arc::new(AtomicUsize::new(sites.len()));
        for key in sites {
            let command = Command::new(
                "Storage.clearDataForStorageKey",
                json!({ "storageKey": key, "storageTypes": SITE_DATA }),
            );
            let left = Arc::clone(&left);
            errand.ask(&Session::Page, &command, move |errand, reply| {
                if let Err(error) = reply {
                    tracing::warn!(error, "site data could not be cleared");
                }
                if left.fetch_sub(1, Ordering::Relaxed) > 1 {
                    return;
                }
                errand.shared.sites.settle(errand.storage);
                // Not closed from inside Chromium's own callback: the next turn takes care of it.
                errand.set_life(Life::Lingering);
                errand.shared.outbox.request_collection();
            });
        }
    }

    pub(crate) fn origin(&self) -> Option<&str> {
        self.origin.as_deref()
    }
}

/// Every visit if there is no origin.
fn forget_visits(context: &RequestContext, preference: &str, origin: Option<&str>) {
    let name = CefString::from(preference);
    let known = context
        .preference(Some(&name))
        .and_then(|value| value.dictionary()?.copy(0));
    let Some(mut visits) = known else { return };
    match origin {
        None => {
            visits.clear();
        }
        Some(origin) => {
            let mut sites = CefStringList::new();
            visits.keys(Some(&mut sites));
            for site in sites.into_iter().filter(|site| is_about(site, origin)) {
                visits.remove(Some(&CefString::from(site.as_str())));
            }
        }
    }
    let mut problem = CefString::from("");
    let done = value_create().is_some_and(|mut value| {
        value.set_dictionary(Some(&mut visits));
        context.set_preference(Some(&name), Some(&mut value), Some(&mut problem)) == 1
    });
    if !done {
        tracing::warn!(%problem, "Chromium still knows which sites were visited");
    }
}

/// Chromium writes `https://shop.example:443,*`.
fn is_about(site: &str, origin: &str) -> bool {
    let visited = site.split(',').next().and_then(origin_of);
    visited.is_some() && visited == origin_of(origin)
}

wrap_completion_callback! {
    // Nobody waits for it, but Chromium crashes at the end of the work when there is none.
    struct Done;

    impl CompletionCallback {}
}

wrap_cookie_visitor! {
    // Deletes the cookies a site can read or set.
    struct CookiesOf {
        host: String,
    }

    impl CookieVisitor {
        fn visit(
            &self,
            cookie: Option<&Cookie>,
            _count: c_int,
            _total: c_int,
            delete_cookie: Option<&mut c_int>,
        ) -> c_int {
            if let (Some(cookie), Some(delete)) = (cookie, delete_cookie) {
                *delete = int(concerns(&cookie.domain.to_string(), &self.host));
            }
            1
        }
    }
}

fn concerns(domain: &str, host: &str) -> bool {
    let shared_with_sub_domains = domain.starts_with('.') && belongs_to(host, domain);
    let domain = domain.trim_start_matches('.');
    shared_with_sub_domains || domain.eq_ignore_ascii_case(host)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn visits_are_recognised_by_the_way_chromium_writes_them() {
        let origin = "https://shop.example";
        assert!(is_about("https://shop.example:443,*", origin));
        assert!(!is_about("https://shop.example:8443,*", origin));
        assert!(!is_about("http://shop.example:80,*", origin));
        assert!(!is_about("*,*", origin));
    }

    #[test]
    fn a_site_is_concerned_by_its_own_cookies_and_those_of_its_parents() {
        assert!(concerns("www.shop.example", "www.shop.example"));
        assert!(concerns(".shop.example", "www.shop.example"));
        assert!(!concerns("shop.example", "www.shop.example"));
        assert!(!concerns("other.example", "www.shop.example"));
        assert!(!concerns(".www.shop.example", "shop.example"));
    }
}
