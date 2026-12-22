use crate::mapping::address::{belongs_to, host};

/// Remembers which document the requests of a page belong to.
///
/// Requests are seen on the network thread, sometimes before the interface thread learns that a
/// navigation succeeded. The request for the document itself always comes first, so it announces
/// the document to come.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Attribution {
    committed: String,
    upcoming: Option<Upcoming>,
    blocked: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Upcoming {
    address: String,
    blocked: u32,
}

impl Attribution {
    pub(crate) fn document_requested(&mut self, address: &str) {
        self.upcoming = Some(Upcoming {
            address: address.to_owned(),
            blocked: 0,
        });
    }

    /// The page now shows `address`. Counts restart from what was blocked for it so far.
    pub(crate) fn committed(&mut self, address: &str) {
        self.blocked = self.upcoming.take().map_or(0, |upcoming| upcoming.blocked);
        address.clone_into(&mut self.committed);
    }

    /// The navigation was abandoned, or became a download.
    pub(crate) fn abandoned(&mut self) {
        self.upcoming = None;
    }

    /// Address of the document that makes a request, given the site Chromium attributes it to.
    pub(crate) fn document(&self, site: &str) -> &str {
        match &self.upcoming {
            Some(upcoming) if is_from(&upcoming.address, site) => &upcoming.address,
            _ => &self.committed,
        }
    }

    /// Address of the document on its way, or else of the one on screen.
    pub(crate) fn latest(&self) -> &str {
        self.upcoming
            .as_ref()
            .map_or(&self.committed, |upcoming| &upcoming.address)
    }

    /// Whether `address` is the page itself, rather than something in it.
    pub(crate) fn is_document(&self, address: &str) -> bool {
        without_fragment(self.latest()) == without_fragment(address)
    }

    /// Counts a blocked request; gives the new total if it concerns the document on screen.
    pub(crate) fn blocked(&mut self, site: &str) -> Option<u32> {
        match &mut self.upcoming {
            Some(upcoming) if is_from(&upcoming.address, site) => {
                upcoming.blocked = upcoming.blocked.saturating_add(1);
                None
            }
            _ => {
                self.blocked = self.blocked.saturating_add(1);
                Some(self.blocked)
            }
        }
    }

    pub(crate) fn total(&self) -> u32 {
        self.blocked
    }
}

fn without_fragment(address: &str) -> &str {
    address.split('#').next().unwrap_or_default()
}

fn is_from(address: &str, site: &str) -> bool {
    match (host(address), host(site)) {
        (Some(host), Some(site)) => belongs_to(&host, &site),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requests_of_a_document_that_just_arrived_are_its_own() {
        let mut page = Attribution::default();
        page.committed("https://old.example/a");
        page.document_requested("https://www.new.example/b");
        assert_eq!(
            page.document("https://new.example/"),
            "https://www.new.example/b"
        );
        assert_eq!(
            page.document("https://old.example/"),
            "https://old.example/a"
        );
    }

    #[test]
    fn what_was_blocked_before_the_document_appeared_is_not_lost() {
        let mut page = Attribution::default();
        page.document_requested("https://new.example/");
        assert_eq!(page.blocked("https://new.example/"), None);
        page.committed("https://new.example/");
        assert_eq!(page.total(), 1);
        assert_eq!(page.blocked("https://new.example/"), Some(2));
    }

    #[test]
    fn a_new_document_starts_from_zero() {
        let mut page = Attribution::default();
        page.committed("https://a.example/");
        page.blocked("https://a.example/");
        page.document_requested("https://a.example/next");
        page.committed("https://a.example/next");
        assert_eq!(page.total(), 0);
    }

    #[test]
    fn a_download_does_not_steal_the_requests_of_the_page() {
        let mut page = Attribution::default();
        page.committed("https://a.example/");
        page.document_requested("https://a.example/file.zip");
        page.abandoned();
        assert_eq!(page.document("https://a.example/"), "https://a.example/");
    }

    #[test]
    fn a_document_is_not_mistaken_for_what_it_contains() {
        let mut page = Attribution::default();
        page.committed("https://a.example/");
        assert!(page.is_document("https://a.example/"));
        page.document_requested("https://b.example/private#part");
        assert!(page.is_document("https://b.example/private"));
        assert!(!page.is_document("https://b.example/private/frame"));
        assert!(!page.is_document("https://a.example/"));
    }

    #[test]
    fn frames_without_a_site_count_for_the_page_on_screen() {
        let mut page = Attribution::default();
        page.committed("https://a.example/");
        page.document_requested("https://b.example/");
        assert_eq!(page.document(""), "https://a.example/");
    }
}
