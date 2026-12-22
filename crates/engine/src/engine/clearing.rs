//! Forgetting what sites kept.

use crate::devtools::{Command, Session};
use crate::mapping::address::{belongs_to, host};
use crate::page::{Life, Page};
use crate::strings::int;
use cef::{
    CompletionCallback, Cookie, CookieVisitor, ImplCompletionCallback, ImplCookieManager,
    ImplCookieVisitor, ImplRequestContext, RequestContext, WrapCompletionCallback,
    WrapCookieVisitor, rc::Rc, wrap_completion_callback, wrap_cookie_visitor,
};
use serde_json::json;
use std::os::raw::c_int;
use std::sync::Arc;

/// Everything a site can keep besides cookies and the network cache.
const SITE_DATA: &str = "file_systems,indexeddb,local_storage,shader_cache,websql,service_workers,\
                         cache_storage,shared_storage,storage_buckets";
/// Understood by the protocol as every site.
const EVERY_SITE: &str = "*";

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
    pub(crate) fn finish(&self, errand: &Arc<Page>) {
        if !self.cookies {
            errand.close_now();
            return;
        }
        let origin = self.origin.as_deref().unwrap_or(EVERY_SITE);
        let command = Command::new(
            "Storage.clearDataForOrigin",
            json!({ "origin": origin, "storageTypes": SITE_DATA }),
        );
        errand.ask(&Session::Page, &command, |errand, reply| {
            if let Err(error) = reply {
                tracing::warn!(error, "site data could not be cleared");
            }
            // Not closed from inside Chromium's own callback: the next turn takes care of it.
            errand.set_life(Life::Lingering);
            errand.shared.outbox.request_collection();
        });
    }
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
    fn a_site_is_concerned_by_its_own_cookies_and_those_of_its_parents() {
        assert!(concerns("www.shop.example", "www.shop.example"));
        assert!(concerns(".shop.example", "www.shop.example"));
        assert!(!concerns("shop.example", "www.shop.example"));
        assert!(!concerns("other.example", "www.shop.example"));
        assert!(!concerns(".www.shop.example", "shop.example"));
    }
}
