use crate::mapping::address::{keeps_secrets, site_origin};
use solstice_domain::permissions::PermissionKind;
use std::time::{Duration, Instant};
use url::Url;

/// Where a page is, and where it is going. Addresses here come from the browser side of
/// Chromium, never from the page.
#[derive(Clone, Debug, Default)]
pub(crate) struct Visit {
    address: String,
    /// Origins of the current document and of the one before: a login is often reported while the
    /// page is already leaving.
    origins: [Option<String>; 2],
    /// A new document is on its way.
    navigating: bool,
    /// Chromium shows a page of its own in place of the site: the viewer of a document, or what it
    /// says of a failure. That page has a size of its own.
    is_replaced: bool,
    /// Another page opened this one for an address that has not answered yet.
    awaited: bool,
    /// What the application asked for, which may be more than what a page may do.
    wish: Option<Wish>,
    icon: Icon,
    /// When the user last clicked, typed or chose an address, and whether it was in the document
    /// on screen.
    gesture: Option<Gesture>,
    /// Permissions granted to the current document only.
    pub(crate) granted: Vec<(String, Vec<PermissionKind>)>,
}

impl Visit {
    pub(crate) fn address(&self) -> &str {
        &self.address
    }

    /// The application wants to show an address, or to move in the history if there is none.
    pub(crate) fn wish(&mut self, address: Option<&str>) {
        self.wish = Some(address.map_or(Wish::History, |address| Wish::Address(normal(address))));
    }

    /// Whether the application itself asked for this navigation. Only counts once.
    pub(crate) fn was_wished(&mut self, address: &str) -> bool {
        match self.wish.take() {
            Some(Wish::Address(wished)) => wished == normal(address),
            Some(Wish::History) => true,
            None => false,
        }
    }

    pub(crate) fn started(&mut self) {
        self.navigating = true;
    }

    /// Nothing is loading any more, whether the navigation succeeded or not.
    pub(crate) fn settled(&mut self) {
        self.navigating = false;
        self.wish = None;
    }

    pub(crate) fn replaced(&mut self) {
        self.is_replaced = true;
    }

    /// Whether the size of what is shown is that of the site.
    pub(crate) fn shows_the_site(&self) -> bool {
        !self.is_replaced
    }

    /// Another page opened this one for an address, which its tab bears from now on.
    pub(crate) fn awaits(&mut self) {
        self.awaited = true;
    }

    /// The awaited address answered, be it with a failure.
    pub(crate) fn answered(&mut self) {
        self.awaited = false;
    }

    /// Whether nothing comes from the awaited address after all. Says so once.
    pub(crate) fn was_let_down(&mut self) -> bool {
        std::mem::take(&mut self.awaited)
    }

    /// The page shows a new document.
    pub(crate) fn committed(&mut self, address: &str) {
        self.answered();
        address.clone_into(&mut self.address);
        self.navigating = false;
        self.is_replaced = false;
        self.wish = None;
        self.icon = Icon::Unknown;
        if let Some(gesture) = &mut self.gesture {
            gesture.in_document = false;
        }
        let origin = site_origin(address);
        if origin != self.origins[0] {
            self.origins = [origin, self.origins[0].take()];
        }
    }

    /// The address changed; tells whether it did so inside the current document.
    pub(crate) fn moved(&mut self, address: &str) -> bool {
        if self.navigating || address == self.address {
            return false;
        }
        address.clone_into(&mut self.address);
        true
    }

    pub(crate) fn touched(&mut self, now: Instant) {
        self.gesture = Some(Gesture {
            at: now,
            in_document: true,
        });
    }

    /// Whether the user just acted, here or on the page that led here.
    pub(crate) fn was_touched_lately(&self, now: Instant) -> bool {
        self.gesture.is_some_and(|gesture| gesture.is_recent(now))
    }

    /// Whether the user just acted in the document on screen.
    pub(crate) fn has_gesture(&self, now: Instant) -> bool {
        self.gesture
            .is_some_and(|gesture| gesture.in_document && gesture.is_recent(now))
    }

    pub(crate) fn icon_found(&mut self) {
        self.icon = Icon::Known;
    }

    pub(crate) fn loaded(&mut self, now: Instant) {
        if self.icon == Icon::Unknown {
            self.icon = Icon::MissingSince(now);
        }
    }

    /// Whether the page turns out to have no icon. Says so once.
    pub(crate) fn has_no_icon(&mut self, now: Instant) -> bool {
        let Icon::MissingSince(since) = self.icon else {
            return false;
        };
        let sure = now.saturating_duration_since(since) >= ICON_DELAY;
        if sure {
            self.icon = Icon::Known;
        }
        sure
    }

    /// Origin of the page if it may be given passwords.
    pub(crate) fn secret_origin(&self) -> Option<&str> {
        self.origins[0]
            .as_deref()
            .filter(|origin| keeps_secrets(origin))
    }

    /// The trusted form of `claimed`, if the page is or just was there and may handle passwords.
    pub(crate) fn recognise(&self, claimed: &str) -> Option<&str> {
        self.origins
            .iter()
            .flatten()
            .map(String::as_str)
            .find(|origin| *origin == claimed && keeps_secrets(origin))
    }
}

/// As long as Chromium itself trusts a gesture.
const GESTURE_LASTS: Duration = Duration::from_secs(5);

#[derive(Clone, Copy, Debug)]
struct Gesture {
    at: Instant,
    in_document: bool,
}

impl Gesture {
    fn is_recent(self, now: Instant) -> bool {
        now.saturating_duration_since(self.at) < GESTURE_LASTS
    }
}

/// Chromium announces icons a little after a page is loaded.
const ICON_DELAY: Duration = Duration::from_millis(250);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Icon {
    #[default]
    Unknown,
    MissingSince(Instant),
    /// The application knows the icon, or that there is none.
    Known,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Wish {
    Address(String),
    History,
}

/// Chromium writes addresses its own way, and hides that a source is shown.
fn normal(address: &str) -> String {
    let address = address.strip_prefix("view-source:").unwrap_or(address);
    Url::parse(address).map_or_else(|_| address.to_owned(), String::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_page_waits_in_vain_only_if_nothing_answers() {
        let mut visit = Visit::default();
        assert!(!visit.was_let_down(), "the application opened it");
        visit.awaits();
        assert!(visit.was_let_down());
        assert!(!visit.was_let_down(), "it was said");
        visit.awaits();
        visit.committed("https://a.example/");
        assert!(!visit.was_let_down());
    }

    #[test]
    fn a_change_of_address_inside_a_document_is_reported_once() {
        let mut visit = Visit::default();
        visit.started();
        visit.committed("https://a.example/");
        assert!(visit.moved("https://a.example/#part"));
        assert!(!visit.moved("https://a.example/#part"));
    }

    #[test]
    fn the_address_of_a_document_on_its_way_is_not_a_move() {
        let mut visit = Visit::default();
        visit.committed("https://a.example/");
        visit.started();
        assert!(!visit.moved("https://b.example/"));
        visit.settled();
        assert!(visit.moved("https://a.example/#part"));
    }

    #[test]
    fn a_gesture_counts_for_a_few_seconds_and_for_one_document() {
        let start = Instant::now();
        let after = |seconds| start + Duration::from_secs(seconds);
        let mut visit = Visit::default();
        assert!(!visit.has_gesture(start) && !visit.was_touched_lately(start));
        visit.touched(start);
        assert!(visit.has_gesture(after(4)) && !visit.has_gesture(after(5)));
        visit.committed("https://a.example/");
        assert!(!visit.has_gesture(after(1)), "another document");
        assert!(visit.was_touched_lately(after(1)), "but the same person");
        assert!(!visit.was_touched_lately(after(5)));
    }

    #[test]
    fn a_login_reported_while_leaving_still_belongs_to_its_site() {
        let mut visit = Visit::default();
        visit.committed("https://login.example/form");
        visit.committed("https://app.example/home");
        assert_eq!(
            visit.recognise("https://login.example"),
            Some("https://login.example")
        );
        assert_eq!(visit.recognise("https://bank.example"), None);
        visit.committed("https://app.example/other");
        assert_eq!(
            visit.recognise("https://login.example"),
            Some("https://login.example")
        );
        visit.committed("https://third.example/");
        assert_eq!(visit.recognise("https://login.example"), None);
    }

    #[test]
    fn a_readable_connection_never_gets_passwords() {
        let mut visit = Visit::default();
        visit.committed("http://shop.example/login");
        assert_eq!(visit.recognise("http://shop.example"), None);
        assert_eq!(visit.secret_origin(), None);
    }

    #[test]
    fn a_wish_of_the_application_counts_for_one_navigation_to_its_address() {
        let mut visit = Visit::default();
        visit.wish(Some("https://A.example"));
        assert!(visit.was_wished("https://a.example/"));
        assert!(!visit.was_wished("https://a.example/"));

        visit.wish(Some("https://a.example"));
        assert!(!visit.was_wished("file:///etc/hosts"));

        visit.wish(Some("view-source:https://a.example/"));
        assert!(visit.was_wished("https://a.example/"));
    }

    #[test]
    fn a_page_is_without_an_icon_only_after_a_moment_and_once() {
        let (mut visit, start) = (Visit::default(), Instant::now());
        assert!(!visit.has_no_icon(start + ICON_DELAY));
        visit.loaded(start);
        assert!(!visit.has_no_icon(start));
        assert!(visit.has_no_icon(start + ICON_DELAY));
        assert!(!visit.has_no_icon(start + ICON_DELAY));

        visit.committed("https://a.example/");
        visit.loaded(start);
        visit.icon_found();
        assert!(!visit.has_no_icon(start + ICON_DELAY));
    }

    #[test]
    fn a_page_cannot_use_an_old_wish() {
        let mut visit = Visit::default();
        visit.wish(None);
        visit.settled();
        assert!(!visit.was_wished("file:///etc/hosts"));
    }
}
