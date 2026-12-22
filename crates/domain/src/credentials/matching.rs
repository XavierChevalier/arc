//! Which passwords a page may be offered, and which one it may receive without asking.

use super::CredentialSummary;
use crate::ids::ProfileId;
use crate::permissions::Origin;
use std::cmp::Reverse;

/// How well a credential fits a page, from the weakest to the strongest.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MatchLevel {
    /// Saved elsewhere on the site, such as `login.example.com` for `www.example.com`. Worth
    /// suggesting, but sub-domains may belong to other people: the user has to choose it.
    SameSite,
    /// Saved on this very origin.
    Exact,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CredentialMatch<'a> {
    pub credential: &'a CredentialSummary,
    pub level: MatchLevel,
}

/// The credentials to list under a login form, best first. `page` is an origin or an address.
pub fn suggestions<'a>(
    known: &'a [CredentialSummary],
    profile: ProfileId,
    page: &str,
) -> Vec<CredentialMatch<'a>> {
    let Some(page) = Origin::parse(page) else {
        return Vec::new();
    };
    let mut matches: Vec<_> = known
        .iter()
        .filter(|credential| credential.profile == profile)
        .filter_map(|credential| {
            let level = match_level(credential, &page)?;
            Some(CredentialMatch { credential, level })
        })
        .collect();
    matches.sort_by_key(|found| Reverse((found.level, found.credential.updated_at)));
    matches
}

/// The credential to fill in as soon as the form shows. Only on the origin where it was saved,
/// and only when nobody on the network could have put the form there to collect it.
pub fn autofill<'a>(
    known: &'a [CredentialSummary],
    profile: ProfileId,
    page: &str,
) -> Option<&'a CredentialSummary> {
    if !Origin::parse(page)?.is_secure() {
        return None;
    }
    suggestions(known, profile, page)
        .into_iter()
        .find(|found| found.level == MatchLevel::Exact)
        .map(|found| found.credential)
}

fn match_level(credential: &CredentialSummary, page: &Origin) -> Option<MatchLevel> {
    let saved_on = Origin::parse(&credential.origin)?;
    // Local files share one origin: a password saved for one would be offered to all.
    if !page.is_specific() || !saved_on.is_specific() {
        return None;
    }
    if saved_on.is_encrypted() && !page.is_encrypted() {
        // Anyone on the way could read it, or have written the page that asks for it.
        return None;
    }
    if saved_on == *page {
        Some(MatchLevel::Exact)
    } else {
        saved_on.is_same_site(page).then_some(MatchLevel::SameSite)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::CredentialId;
    use crate::time::Timestamp;
    use proptest::prelude::*;

    const PROFILE: ProfileId = ProfileId(1);

    fn saved(id: u64, origin: &str) -> CredentialSummary {
        CredentialSummary {
            id: CredentialId(id),
            profile: PROFILE,
            origin: origin.into(),
            username: "ada".into(),
            updated_at: Timestamp(id.cast_signed()),
        }
    }

    fn levels(origin: &str, page: &str) -> Vec<MatchLevel> {
        let known = [saved(1, origin)];
        let found = suggestions(&known, PROFILE, page);
        found.into_iter().map(|found| found.level).collect()
    }

    #[test]
    fn a_password_is_filled_where_it_was_saved() {
        let known = [saved(1, "https://example.com")];
        let filled = autofill(&known, PROFILE, "https://example.com/login?next=/");
        assert_eq!(filled, Some(&known[0]));
    }

    #[test]
    fn a_password_is_offered_but_never_filled_elsewhere_on_the_site() {
        for page in [
            "https://www.example.com",
            "https://login.example.com",
            "https://example.com:8443",
        ] {
            assert_eq!(levels("https://example.com", page), [MatchLevel::SameSite]);
            let known = [saved(1, "https://example.com")];
            assert_eq!(autofill(&known, PROFILE, page), None, "{page}");
        }
    }

    #[test]
    fn a_password_is_never_offered_to_another_site() {
        for (origin, page) in [
            ("https://example.com", "https://example.org"),
            ("https://example.com", "https://example.com.evil.test"),
            ("https://example.com", "https://notexample.com"),
            ("https://ada.github.io", "https://bob.github.io"),
            ("https://example.com", "null"),
            ("not an origin", "https://example.com"),
        ] {
            assert_eq!(levels(origin, page), [], "{page}");
        }
    }

    #[test]
    fn an_insecure_page_never_receives_a_password_saved_on_a_secure_one() {
        assert_eq!(levels("https://example.com", "http://example.com"), []);
        assert_eq!(levels("https://localhost", "http://localhost"), []);
        // The other way round is a site that became secure: good news.
        let upgraded = levels("http://example.com", "https://example.com");
        assert_eq!(upgraded, [MatchLevel::SameSite]);
    }

    #[test]
    fn an_insecure_page_has_to_wait_for_the_user_even_on_the_same_origin() {
        let known = [
            saved(1, "http://example.com"),
            saved(2, "http://localhost:3000"),
        ];
        assert_eq!(
            levels("http://example.com", "http://example.com"),
            [MatchLevel::Exact]
        );
        assert_eq!(autofill(&known, PROFILE, "http://example.com"), None);
        let local = autofill(&known, PROFILE, "http://localhost:3000/login");
        assert_eq!(local, Some(&known[1]));
    }

    #[test]
    fn local_files_are_offered_nothing() {
        assert_eq!(levels("file:///a.html", "file:///b.html"), []);
    }

    #[test]
    fn the_best_then_the_latest_password_comes_first() {
        let known = [
            saved(1, "https://example.com"),
            saved(4, "https://login.example.com"),
            saved(3, "https://example.com"),
            saved(2, "https://www.example.com"),
        ];
        let found = suggestions(&known, PROFILE, "https://example.com");
        let ids: Vec<_> = found.iter().map(|found| found.credential.id.0).collect();
        assert_eq!(ids, [3, 1, 4, 2]);
    }

    #[test]
    fn profiles_do_not_see_each_others_passwords() {
        let known = [saved(1, "https://example.com")];
        assert!(suggestions(&known, ProfileId(2), "https://example.com").is_empty());
    }

    proptest! {
        #[test]
        fn what_is_filled_was_always_saved_on_the_same_secure_origin(
            origins in proptest::collection::vec("https?://(a\\.)?(x|y)\\.test(:81)?", 0..8),
            page in "https?://(a\\.)?(x|y)\\.test(:81)?",
        ) {
            let known: Vec<_> = origins.iter().zip(1..).map(|(origin, id)| saved(id, origin)).collect();
            if let Some(credential) = autofill(&known, PROFILE, &page) {
                prop_assert_eq!(&credential.origin, &page);
                prop_assert!(page.starts_with("https:"));
            }
        }
    }
}
