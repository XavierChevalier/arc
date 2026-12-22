use super::{FilterRequest, Judgement, RequestFilter};
use crate::mapping::address::{belongs_to, host};
use solstice_application::ports::engine::NetworkPolicy;
use std::sync::Arc;

/// The user's wishes and the compiled lists, as one immutable value: a change replaces it, so the
/// network thread never waits for the interface.
#[derive(Clone, Debug, Default)]
pub(crate) struct Policy {
    pub(crate) wishes: NetworkPolicy,
    pub(crate) filter: Option<Arc<dyn RequestFilter>>,
}

impl Policy {
    pub(crate) fn judge(&self, request: &FilterRequest<'_>) -> Judgement {
        self.filter_for(request.document)
            .map_or(Judgement::Allow, |filter| filter.judge(request))
    }

    /// The filter, unless the user exempted the site of `document`.
    pub(crate) fn filter_for(&self, document: &str) -> Option<&dyn RequestFilter> {
        let filter = self
            .filter
            .as_deref()
            .filter(|_| self.wishes.block_trackers)?;
        let exempted = host(document).is_some_and(|host| {
            self.wishes
                .tracker_exceptions
                .iter()
                .any(|exception| belongs_to(&host, exception))
        });
        (!exempted).then_some(filter)
    }

    /// Request headers that tell sites not to sell or share what they learn.
    pub(crate) fn signals(&self) -> &'static [(&'static str, &'static str)] {
        if self.wishes.global_privacy_control {
            &[("Sec-GPC", "1"), ("DNT", "1")]
        } else {
            &[]
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Cosmetics, ResourceKind};
    use super::*;

    #[derive(Debug)]
    struct BlocksEverything;

    impl RequestFilter for BlocksEverything {
        fn judge(&self, _: &FilterRequest<'_>) -> Judgement {
            Judgement::Block
        }

        fn cosmetics(&self, _: &str) -> Cosmetics {
            Cosmetics {
                selectors: vec![".ad".into()],
                ..Cosmetics::default()
            }
        }

        fn selectors_for(&self, _: &[String], _: &[String], _: &[String]) -> Vec<String> {
            Vec::new()
        }
    }

    fn policy(block_trackers: bool, exceptions: &[&str]) -> Policy {
        Policy {
            wishes: NetworkPolicy {
                block_trackers,
                tracker_exceptions: exceptions.iter().map(ToString::to_string).collect(),
                ..NetworkPolicy::default()
            },
            filter: Some(Arc::new(BlocksEverything)),
        }
    }

    fn judge(policy: &Policy, document: &str) -> Judgement {
        policy.judge(&FilterRequest {
            url: "https://ads.example/",
            document,
            method: "GET",
            kind: ResourceKind::Script,
        })
    }

    #[test]
    fn nothing_is_blocked_unless_the_user_wants_it() {
        assert_eq!(
            judge(&policy(false, &[]), "https://news.example/"),
            Judgement::Allow
        );
        assert_eq!(
            judge(&policy(true, &[]), "https://news.example/"),
            Judgement::Block
        );
    }

    #[test]
    fn an_exempted_site_and_its_sub_domains_are_left_alone() {
        let policy = policy(true, &["news.example"]);
        assert_eq!(
            judge(&policy, "https://www.news.example/a"),
            Judgement::Allow
        );
        assert_eq!(judge(&policy, "https://other.example/"), Judgement::Block);
        assert!(policy.filter_for("https://news.example/").is_none());
        assert!(policy.filter_for("https://other.example/").is_some());
    }

    #[test]
    fn privacy_signals_are_sent_only_when_asked_for() {
        let mut policy = policy(true, &[]);
        assert!(policy.signals().is_empty());
        policy.wishes.global_privacy_control = true;
        assert!(policy.signals().contains(&("Sec-GPC", "1")));
    }
}
