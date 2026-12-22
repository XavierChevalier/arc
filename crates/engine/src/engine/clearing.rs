//! Forgetting what sites kept.

use super::sites::Sites;
use super::{CefEngine, Opening, Task, browser};
use crate::devtools::{Command, Session};
use crate::mapping::address::{belongs_to, host};
use crate::page::{EMPTY, Life, Page, Role};
use crate::strings::int;
use cef::{
    CefString, CefStringList, CompletionCallback, Cookie, CookieVisitor, ImplCompletionCallback,
    ImplCookieManager, ImplCookieVisitor, ImplDictionaryValue, ImplPreferenceManager,
    ImplRequestContext, ImplValue, RequestContext, WrapCompletionCallback, WrapCookieVisitor,
    rc::Rc, value_create, wrap_completion_callback, wrap_cookie_visitor,
};
use serde_json::json;
use solstice_application::ports::engine::StorageKind;
use solstice_domain::web_address::origin_of;
use std::os::raw::c_int;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

/// Whatever a site can keep. Naming the kinds one by one leaves the list of these sites behind.
const SITE_DATA: &str = "all";
/// Which sites were visited, when and how much, among the permissions of sites. Chromium keeps it
/// to guess which ones matter.
const VISITS: [&str; 2] = [
    "profile.content_settings.exceptions.site_engagement",
    "profile.content_settings.exceptions.media_engagement",
];

/// What keeps things without being a site, and is never noted: the files of this machine, all
/// together, and the developer tools.
const NOT_SITES: [&str; 2] = ["file:///", "devtools://devtools/"];

/// How long a clearing waits for pages that are closing. One may ask the user first, or be stuck.
const LAST_WORDS: Duration = Duration::from_secs(2);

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

    /// The storages to clear, which leave the list. They stay there when what they hold does:
    /// nothing else tells what a later clearing has to clear.
    fn take(&self, sites: &Sites, storage: StorageKind) -> Vec<String> {
        if !self.cookies {
            return Vec::new();
        }
        let mut keys = sites.take(storage, self.origin.as_deref());
        if self.origin.is_none() {
            keys.extend(NOT_SITES.map(str::to_owned));
        }
        keys
    }

    /// The rest, which takes a page that has access to the storage. It closes when it is done.
    fn finish(errand: &Arc<Page>, sites: Vec<String>) {
        if sites.is_empty() {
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
}

impl CefEngine {
    pub(super) fn clear(&mut self, storage: StorageKind, clearing: Clearing) {
        if clearing.origin.is_none() {
            self.storages.forget_visits(storage);
        }
        let page = Page::new(&self.shared, Role::Errand, storage, None);
        self.others.push(Arc::clone(&page));
        self.begin(page, Task::Clear(clearing, Instant::now()));
    }

    /// Pages are often closed and what they kept cleared in one go. They may still write until
    /// they are gone: that would stay, and their names with it.
    pub(super) fn is_early(&self, opening: &Opening) -> bool {
        let Task::Clear(_, asked) = &opening.task else {
            return false;
        };
        let leaves = |page: &Arc<Page>| {
            page.storage == opening.page.storage
                && page.role != Role::Errand
                && page.life() == Life::Closing
        };
        asked.elapsed() < LAST_WORDS && self.everyone().iter().any(leaves)
    }

    pub(super) fn carry_out(
        &self,
        clearing: &Clearing,
        errand: &Arc<Page>,
        context: &mut RequestContext,
    ) {
        clearing.start(context);
        if !browser::create(errand, context, EMPTY) {
            return;
        }
        let sites = clearing.take(&self.shared.sites, errand.storage);
        if clearing.cookies {
            self.note_open_sites(errand.storage);
        }
        Clearing::finish(errand, sites);
    }

    /// Documents that are still there can keep something again.
    fn note_open_sites(&self, storage: StorageKind) {
        for page in self.everyone().iter().filter(|it| it.storage == storage) {
            for key in page.tools.storage_keys() {
                self.shared.sites.note(storage, &key);
            }
        }
    }
}

impl Page {
    /// Whether it is there to clear a storage. Other errands put something on paper.
    pub(super) fn is_clearing(&self) -> bool {
        self.role == Role::Errand && self.leaflet.get().is_none()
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
    use solstice_domain::ids::ProfileId;

    const PRIVATE: StorageKind = StorageKind::Ephemeral(ProfileId(1));
    const SHOP: &str = "https://shop.example";

    /// A site was visited, then some of it is cleared.
    fn taken(sites: &Sites, origin: Option<&str>, cookies: bool) -> Vec<String> {
        let clearing = Clearing {
            origin: origin.map(str::to_owned),
            cookies,
            cache: true,
        };
        clearing.take(sites, PRIVATE)
    }

    #[test]
    fn a_storage_that_is_not_cleared_is_still_known() {
        let sites = Sites::new("/nowhere".into());
        sites.note(PRIVATE, SHOP);
        assert!(taken(&sites, None, false).is_empty());
        assert!(taken(&sites, Some(SHOP), false).is_empty());
        assert_eq!(taken(&sites, None, true)[0], "https://shop.example/");
    }

    #[test]
    fn local_files_and_the_developer_tools_go_with_everything_and_not_with_one_site() {
        let sites = Sites::new("/nowhere".into());
        let everything = ["file:///", "devtools://devtools/"];
        assert_eq!(taken(&sites, None, true), everything);
        assert_eq!(taken(&sites, Some(SHOP), true), ["https://shop.example/"]);
    }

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
