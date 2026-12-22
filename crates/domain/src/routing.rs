//! "Links that match X open in Y."

use crate::ids::{RuleId, SpaceId};
use crate::web_address::{host_of, without_www};
use regex::{Regex, RegexBuilder};
use serde::{Deserialize, Serialize};
use thiserror::Error;
use url::Url;

/// Bounds the memory of a compiled expression: rules may come from an imported file.
const REGEX_SIZE_LIMIT: usize = 1 << 20;
const MAX_PATTERN_LEN: usize = 2_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum MatchKind {
    Contains,
    /// The host itself or any of its sub-domains.
    Host,
    Prefix,
    Regex,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum RouteTarget {
    Space(SpaceId),
    MiniWindow,
    ActiveSpace,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoutingRule {
    pub id: RuleId,
    pub kind: MatchKind,
    pub pattern: String,
    pub target: RouteTarget,
    pub enabled: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Error)]
pub enum PatternError {
    #[error("the pattern is empty")]
    Empty,
    #[error("the pattern is too long")]
    TooLong,
    #[error("not the name of a site")]
    NotAHost,
    #[error("the expression is too complex")]
    TooComplex,
    #[error("invalid expression: {0}")]
    Syntax(String),
}

/// Checks a pattern before it is saved.
pub fn validate_pattern(kind: MatchKind, pattern: &str) -> Result<(), PatternError> {
    Matcher::new(kind, pattern).map(|_| ())
}

/// Rules ready to be evaluated, in the order the user gave them.
#[derive(Clone, Debug, Default)]
pub struct RoutingTable {
    routes: Vec<(Matcher, RouteTarget)>,
    problems: Vec<(RuleId, PatternError)>,
}

impl RoutingTable {
    /// Skips disabled rules, and rules that cannot be used: see [`Self::problems`].
    pub fn new(rules: &[RoutingRule]) -> Self {
        let mut table = Self::default();
        for rule in rules.iter().filter(|rule| rule.enabled) {
            match Matcher::new(rule.kind, &rule.pattern) {
                Ok(matcher) => table.routes.push((matcher, rule.target)),
                Err(error) => table.problems.push((rule.id, error)),
            }
        }
        table
    }

    /// Where the first rule that matches sends the address; `None` when no rule does.
    pub fn route(&self, url: &str) -> Option<RouteTarget> {
        let address = Address::new(url);
        self.routes
            .iter()
            .find(|(matcher, _)| matcher.matches(&address))
            .map(|(_, target)| *target)
    }

    /// Enabled rules left out because of their pattern.
    pub fn problems(&self) -> &[(RuleId, PatternError)] {
        &self.problems
    }
}

/// An address in the forms the matchers compare.
struct Address {
    /// As Chromium writes it.
    full: String,
    lower: String,
    host: Option<String>,
}

impl Address {
    fn new(url: &str) -> Self {
        let full = Url::parse(url.trim()).map_or_else(|_| url.trim().to_owned(), Into::into);
        Self {
            lower: full.to_lowercase(),
            host: host_of(&full),
            full,
        }
    }
}

#[derive(Clone, Debug)]
enum Matcher {
    Contains(String),
    Host(String),
    Prefix(String),
    Regex(Regex),
}

impl Matcher {
    fn new(kind: MatchKind, pattern: &str) -> Result<Self, PatternError> {
        let pattern = pattern.trim();
        if pattern.is_empty() {
            return Err(PatternError::Empty);
        }
        if pattern.len() > MAX_PATTERN_LEN {
            return Err(PatternError::TooLong);
        }
        match kind {
            MatchKind::Contains => Ok(Self::Contains(pattern.to_lowercase())),
            MatchKind::Prefix => Ok(Self::Prefix(pattern.to_lowercase())),
            MatchKind::Host => host_pattern(pattern).map(Self::Host),
            MatchKind::Regex => RegexBuilder::new(pattern)
                .size_limit(REGEX_SIZE_LIMIT)
                .dfa_size_limit(REGEX_SIZE_LIMIT)
                .build()
                .map(Self::Regex)
                .map_err(|error| match error {
                    regex::Error::CompiledTooBig(_) => PatternError::TooComplex,
                    other => PatternError::Syntax(other.to_string()),
                }),
        }
    }

    fn matches(&self, address: &Address) -> bool {
        match self {
            Self::Contains(text) => address.lower.contains(text),
            Self::Host(host) => address.host.as_deref().is_some_and(|candidate| {
                candidate
                    .strip_suffix(host.as_str())
                    .is_some_and(|rest| rest.is_empty() || rest.ends_with('.'))
            }),
            Self::Prefix(prefix) => has_prefix(&address.lower, prefix),
            Self::Regex(regex) => regex.is_match(&address.full),
        }
    }
}

/// People write `github.com/acme` as often as they paste the whole address: without a scheme in
/// the pattern, neither the scheme nor `www.` of the address counts.
fn has_prefix(address: &str, prefix: &str) -> bool {
    address.starts_with(prefix)
        || address.split_once("://").is_some_and(|(_, rest)| {
            rest.starts_with(prefix) || without_leading_www(rest).starts_with(prefix)
        })
}

fn without_leading_www(rest: &str) -> &str {
    rest.strip_prefix("www.").unwrap_or(rest)
}

/// Accepts `example.com`, `*.example.com` or a whole address, in any script.
fn host_pattern(pattern: &str) -> Result<String, PatternError> {
    let pattern = pattern.strip_prefix("*.").unwrap_or(pattern);
    let url = if pattern.contains("://") {
        pattern.to_owned()
    } else {
        format!("https://{pattern}")
    };
    host_of(&url)
        .map(|host| without_www(&host).to_owned())
        .ok_or(PatternError::NotAHost)
}

#[cfg(test)]
mod tests {
    use super::*;
    use MatchKind::{Contains, Host, Prefix};
    use proptest::prelude::*;

    const TARGET: RouteTarget = RouteTarget::Space(SpaceId(7));

    fn rule(id: u64, kind: MatchKind, pattern: &str, target: RouteTarget) -> RoutingRule {
        RoutingRule {
            id: RuleId(id),
            kind,
            pattern: pattern.into(),
            target,
            enabled: true,
        }
    }

    fn matches(kind: MatchKind, pattern: &str, url: &str) -> bool {
        let table = RoutingTable::new(&[rule(1, kind, pattern, TARGET)]);
        assert_eq!(table.problems(), [], "{pattern}");
        table.route(url) == Some(TARGET)
    }

    #[test]
    fn the_first_rule_that_matches_wins() {
        let table = RoutingTable::new(&[
            rule(1, Contains, "never", RouteTarget::ActiveSpace),
            rule(2, Host, "example.com", RouteTarget::MiniWindow),
            rule(3, Contains, "example", TARGET),
        ]);
        assert_eq!(
            table.route("https://example.com/"),
            Some(RouteTarget::MiniWindow)
        );
        assert_eq!(table.route("https://example.org/"), Some(TARGET));
        assert_eq!(table.route("https://other.org/"), None);
    }

    #[test]
    fn a_disabled_rule_is_ignored() {
        let mut disabled = rule(1, Contains, "example", TARGET);
        disabled.enabled = false;
        assert_eq!(
            RoutingTable::new(&[disabled]).route("https://example.com/"),
            None
        );
    }

    #[test]
    fn a_host_rule_covers_sub_domains_but_not_lookalikes() {
        for pattern in ["example.com", "*.example.com", "https://www.Example.com/a"] {
            assert!(matches(Host, pattern, "https://example.com/"), "{pattern}");
            assert!(matches(Host, pattern, "http://docs.example.com:80/x"));
            assert!(!matches(Host, pattern, "https://notexample.com/"));
            assert!(!matches(Host, pattern, "https://example.com.evil.org/"));
            assert!(!matches(Host, pattern, "https://other.org/?u=example.com"));
        }
        assert!(matches(
            Host,
            "münchen.de",
            "https://www.xn--mnchen-3ya.de/"
        ));
    }

    #[test]
    fn a_prefix_works_with_or_without_the_scheme() {
        let url = "https://www.github.com/Acme/tool";
        for pattern in [
            "https://www.github.com/",
            "www.github.com/acme",
            "github.com/Acme/",
        ] {
            assert!(matches(Prefix, pattern, url), "{pattern}");
        }
        assert!(!matches(Prefix, "https://github.com", url));
        assert!(!matches(Prefix, "hub.com", url));
    }

    #[test]
    fn contains_ignores_case() {
        assert!(matches(Contains, "ISSUES", "https://x.org/a/issues/3"));
        assert!(!matches(Contains, "issues", "https://x.org/a"));
    }

    #[test]
    fn an_expression_is_tested_on_the_whole_address() {
        let pattern = r"^https://[a-z]+\.example\.com/(a|b)$";
        assert!(matches(
            MatchKind::Regex,
            pattern,
            "https://x.example.com/a"
        ));
        assert!(!matches(
            MatchKind::Regex,
            pattern,
            "https://x.example.com/c"
        ));
    }

    #[test]
    fn an_unusable_rule_is_reported_and_the_others_still_apply() {
        let table = RoutingTable::new(&[
            rule(1, MatchKind::Regex, "(", RouteTarget::ActiveSpace),
            rule(2, Host, "not a host", RouteTarget::ActiveSpace),
            rule(3, Contains, " ", RouteTarget::ActiveSpace),
            rule(4, Contains, "example", TARGET),
        ]);
        assert_eq!(table.route("https://example.com/"), Some(TARGET));
        let ids: Vec<RuleId> = table.problems().iter().map(|(id, _)| *id).collect();
        assert_eq!(ids, [RuleId(1), RuleId(2), RuleId(3)]);
        assert!(matches!(table.problems()[0].1, PatternError::Syntax(_)));
        assert_eq!(table.problems()[1].1, PatternError::NotAHost);
        assert_eq!(table.problems()[2].1, PatternError::Empty);
    }

    #[test]
    fn an_expression_too_costly_to_run_is_refused() {
        assert_eq!(
            validate_pattern(MatchKind::Regex, r"((\w{100}){100}){100}"),
            Err(PatternError::TooComplex)
        );
        assert_eq!(
            validate_pattern(Contains, &"a".repeat(MAX_PATTERN_LEN + 1)),
            Err(PatternError::TooLong)
        );
        assert_eq!(validate_pattern(MatchKind::Regex, r"\d+"), Ok(()));
    }

    proptest! {
        #[test]
        fn a_validated_pattern_never_causes_a_problem(
            pattern in "\\PC{0,20}",
            kind in prop::sample::select(vec![Contains, Host, Prefix, MatchKind::Regex]),
            url in "\\PC{0,30}",
        ) {
            let table = RoutingTable::new(&[rule(1, kind, &pattern, TARGET)]);
            prop_assert_eq!(validate_pattern(kind, &pattern).is_ok(), table.problems().is_empty());
            let _ = table.route(&url);
        }
    }
}
