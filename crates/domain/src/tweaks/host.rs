//! Which pages a tweak applies to, and in which order several tweaks add up.

use super::Tweak;
use crate::web_address::without_www;
use url::Url;

/// The one spelling of a host used in tweaks: lower case, encoded, without a leading `www.`.
/// Accepts a whole address. `None` when there is no host in there.
pub fn normalize_host(text: &str) -> Option<String> {
    let text = text.trim();
    let url = if text.contains("://") {
        Url::parse(text).ok()?
    } else {
        // Read as a web address, names get the same treatment as in Chromium.
        Url::parse(&format!("https://{text}")).ok()?
    };
    let host = canonical(url.host_str()?);
    let host = without_www(&host);
    let valid = !host.is_empty()
        && host.split('.').all(|label| !label.is_empty())
        && !host.contains(|c: char| c.is_whitespace() || matches!(c, '*' | '"' | '\'' | '<' | '>'));
    valid.then(|| host.to_owned())
}

/// Whether `host` is `parent` or one of its sub-domains.
fn covers(parent: &str, host: &str) -> bool {
    let (parent, host) = (canonical(parent), canonical(host));
    !parent.is_empty()
        && host
            .strip_suffix(parent.as_str())
            // The dot is what tells `sub.example.com` from `notexample.com`.
            .is_some_and(|rest| rest.is_empty() || rest.ends_with('.'))
}

fn canonical(host: &str) -> String {
    host.trim_end_matches('.').to_ascii_lowercase()
}

impl Tweak {
    /// Whether the tweak was made for the pages of `host`, even if it is turned off.
    pub fn covers(&self, host: &str) -> bool {
        covers(&self.host, host)
    }

    /// Whether an enabled tweak restyles the pages of `host`.
    pub fn applies_to(&self, host: &str) -> bool {
        self.enabled && self.covers(host)
    }
}

/// The tweaks to apply to a page, from the most general to the most specific. The last one wins
/// where they disagree, so what the user decided for a sub-domain prevails; between equals, the
/// latest created does.
pub fn matching<'a>(tweaks: &'a [Tweak], host: &str) -> Vec<&'a Tweak> {
    sorted(tweaks.iter().filter(|tweak| tweak.applies_to(host)))
}

/// Every enabled tweak, in an order in which each page finds its own from general to specific.
pub fn in_merge_order(tweaks: &[Tweak]) -> Vec<&Tweak> {
    sorted(tweaks.iter().filter(|tweak| tweak.enabled))
}

fn sorted<'a>(tweaks: impl Iterator<Item = &'a Tweak>) -> Vec<&'a Tweak> {
    let mut tweaks: Vec<_> = tweaks.collect();
    tweaks.sort_by_key(|tweak| (canonical(&tweak.host).split('.').count(), tweak.id));
    tweaks
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ids::TweakId;
    use proptest::prelude::*;

    fn tweak(id: u64, host: &str) -> Tweak {
        Tweak::new(TweakId(id), host)
    }

    fn ids(tweaks: Vec<&Tweak>) -> Vec<u64> {
        tweaks.into_iter().map(|tweak| tweak.id.0).collect()
    }

    #[test]
    fn a_tweak_covers_its_host_and_every_sub_domain() {
        let tweak = tweak(1, "example.com");
        for host in [
            "example.com",
            "a.example.com",
            "a.b.example.com",
            "EXAMPLE.com.",
        ] {
            assert!(tweak.applies_to(host), "{host}");
        }
    }

    #[test]
    fn a_tweak_does_not_leak_to_hosts_that_merely_look_alike() {
        let tweak = tweak(1, "example.com");
        for host in [
            "notexample.com",
            "example.com.evil.test",
            "example.org",
            "com",
            "",
        ] {
            assert!(!tweak.applies_to(host), "{host}");
        }
    }

    #[test]
    fn a_tweak_without_a_host_applies_nowhere() {
        let mut tweak = tweak(1, "example.com");
        tweak.host = String::new();
        assert!(!tweak.applies_to("example.com") && !tweak.applies_to(""));
    }

    #[test]
    fn a_disabled_tweak_applies_nowhere() {
        let mut tweak = tweak(1, "example.com");
        tweak.enabled = false;
        assert!(tweak.covers("example.com") && !tweak.applies_to("example.com"));
        assert!(in_merge_order(&[tweak]).is_empty());
    }

    #[test]
    fn the_most_specific_then_the_latest_tweak_has_the_last_word() {
        let tweaks = [
            tweak(4, "docs.example.com"),
            tweak(3, "example.com"),
            tweak(2, "example.org"),
            tweak(1, "example.com"),
        ];
        assert_eq!(ids(matching(&tweaks, "docs.example.com")), [1, 3, 4]);
        assert_eq!(ids(in_merge_order(&tweaks)), [1, 2, 3, 4]);
    }

    #[test]
    fn a_host_is_extracted_from_whatever_the_user_pastes() {
        for (text, host) in [
            ("example.com", "example.com"),
            (" https://WWW.Example.com:8080/path ", "example.com"),
            ("www.com", "www.com"),
            ("bücher.example", "xn--bcher-kva.example"),
            ("localhost:3000", "localhost"),
            ("192.168.1.10", "192.168.1.10"),
        ] {
            assert_eq!(normalize_host(text).as_deref(), Some(host), "{text}");
        }
    }

    #[test]
    fn what_is_not_a_host_is_refused() {
        for text in ["", "*", "*.example.com", "a b", "https://", "a..b", "<b>"] {
            assert_eq!(normalize_host(text), None, "{text}");
        }
    }

    proptest! {
        #[test]
        fn a_prefix_matches_only_when_a_dot_separates_it(prefix in "[a-z]{1,8}(\\.[a-z]{1,8})?") {
            let tweak = tweak(1, "example.com");
            let sub_domain = format!("{prefix}.example.com");
            let look_alike = format!("{prefix}example.com");
            prop_assert!(tweak.applies_to(&sub_domain));
            prop_assert!(!tweak.applies_to(&look_alike));
        }

        #[test]
        fn normalising_a_host_twice_changes_nothing(text in any::<String>()) {
            if let Some(host) = normalize_host(&text) {
                prop_assert_eq!(normalize_host(&host), Some(host));
            }
        }
    }
}
