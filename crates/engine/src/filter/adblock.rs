use super::{Cosmetics, FilterRequest, Judgement, RequestFilter, ResourceKind};
use adblock::Engine;
use adblock::lists::{FilterSet, ParseOptions};
use adblock::request::Request;
use std::fmt;

/// Filters in the syntax shared by the well-known community lists.
pub struct AdblockFilter {
    engine: Engine,
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[error("the compiled filters cannot be reused: {0}")]
pub struct FilterCacheError(String);

impl AdblockFilter {
    /// Compiles filter lists. Lines that are not valid UTF-8 or not understood are skipped: lists
    /// are written for several blockers, and one bad line must not disable the others.
    pub fn compile<'a>(lists: impl IntoIterator<Item = &'a [u8]>) -> Self {
        let mut set = FilterSet::new(false);
        for list in lists {
            let text = String::from_utf8_lossy(list).into_owned();
            set.add_filter_list(text, ParseOptions::default());
        }
        Self {
            engine: Engine::new_with_filter_set(set),
        }
    }

    /// Reuses the result of [`Self::to_cache`]. Fails if it was damaged or written by another
    /// version; the caller then compiles the lists again.
    pub fn from_cache(bytes: &[u8]) -> Result<Self, FilterCacheError> {
        let mut engine = Engine::default();
        engine
            .deserialize(bytes)
            .map_err(|error| FilterCacheError(error.to_string()))?;
        Ok(Self { engine })
    }

    pub fn to_cache(&self) -> Vec<u8> {
        self.engine.serialize()
    }
}

impl fmt::Debug for AdblockFilter {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AdblockFilter").finish_non_exhaustive()
    }
}

impl RequestFilter for AdblockFilter {
    fn judge(&self, request: &FilterRequest<'_>) -> Judgement {
        let kind = list_name(request.kind);
        let Ok(parsed) = Request::new(request.url, request.document, kind, request.method) else {
            return Judgement::Allow;
        };
        let result = self.engine.check_network_request(&parsed);
        if result.should_block() {
            Judgement::Block
        } else {
            result
                .rewritten_url
                .filter(|url| url != request.url)
                .map_or(Judgement::Allow, Judgement::Rewrite)
        }
    }

    fn cosmetics(&self, url: &str) -> Cosmetics {
        let found = self.engine.url_cosmetic_resources(url);
        Cosmetics {
            selectors: found.hide_selectors.into_iter().collect(),
            kept: found.exceptions.into_iter().collect(),
            generic: !found.generichide,
        }
    }

    fn selectors_for(&self, classes: &[String], ids: &[String], kept: &[String]) -> Vec<String> {
        let kept = kept.iter().cloned().collect();
        self.engine.hidden_class_id_selectors(classes, ids, &kept)
    }
}

/// Names of the resource types in filter lists.
fn list_name(kind: ResourceKind) -> &'static str {
    match kind {
        ResourceKind::Frame => "subdocument",
        ResourceKind::Script => "script",
        ResourceKind::Stylesheet => "stylesheet",
        ResourceKind::Image => "image",
        ResourceKind::Font => "font",
        ResourceKind::Media => "media",
        ResourceKind::Object => "object",
        ResourceKind::Fetch => "xmlhttprequest",
        ResourceKind::Ping => "ping",
        ResourceKind::WebSocket => "websocket",
        ResourceKind::Other => "other",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIST: &[u8] = b"! Title: test\n\
        ||ads.example^\n\
        ||cdn.example^$script,third-party\n\
        @@||ads.example/allowed.js\n\
        *$removeparam=utm_source\n\
        news.example##.sponsor\n\
        ##.banner-ad\n\
        shop.example#@#.banner-ad\n\
        @@||quiet.example^$generichide\n\
        \xff\xfe not text\n";

    fn filter() -> AdblockFilter {
        AdblockFilter::compile([LIST])
    }

    fn judge(filter: &AdblockFilter, url: &str, kind: ResourceKind) -> Judgement {
        let document = "https://news.example/today";
        filter.judge(&FilterRequest {
            url,
            document,
            method: "GET",
            kind,
        })
    }

    #[test]
    fn a_listed_host_is_blocked_and_its_exception_is_not() {
        let filter = filter();
        let blocked = judge(&filter, "https://ads.example/x.js", ResourceKind::Script);
        let allowed = judge(
            &filter,
            "https://ads.example/allowed.js",
            ResourceKind::Script,
        );
        assert_eq!((blocked, allowed), (Judgement::Block, Judgement::Allow));
    }

    #[test]
    fn a_rule_for_scripts_leaves_pictures_alone() {
        let filter = filter();
        let script = judge(&filter, "https://cdn.example/a", ResourceKind::Script);
        let image = judge(&filter, "https://cdn.example/a", ResourceKind::Image);
        assert_eq!((script, image), (Judgement::Block, Judgement::Allow));
    }

    #[test]
    fn tracking_parameters_are_removed() {
        let url = "https://news.example/data?id=1&utm_source=mail";
        assert_eq!(
            judge(&filter(), url, ResourceKind::Fetch),
            Judgement::Rewrite("https://news.example/data?id=1".into())
        );
    }

    #[test]
    fn an_address_that_makes_no_sense_is_left_to_chromium() {
        assert_eq!(
            judge(&filter(), "not an address", ResourceKind::Other),
            Judgement::Allow
        );
    }

    #[test]
    fn elements_are_hidden_on_their_site_only() {
        let filter = filter();
        let here = filter.cosmetics("https://news.example/today");
        let elsewhere = filter.cosmetics("https://other.example/");
        assert!(here.selectors.contains(&".sponsor".to_owned()));
        assert!(!elsewhere.selectors.contains(&".sponsor".to_owned()));
    }

    #[test]
    fn generic_rules_follow_the_classes_of_the_document() {
        let filter = filter();
        let classes = ["banner-ad".to_owned(), "content".to_owned()];
        let found = filter.selectors_for(&classes, &[], &[]);
        assert_eq!(found, [".banner-ad"]);

        let shop = filter.cosmetics("https://shop.example/");
        assert!(filter.selectors_for(&classes, &[], &shop.kept).is_empty());
        assert!(!filter.cosmetics("https://quiet.example/").generic);
    }

    #[test]
    fn compiled_filters_survive_a_round_trip() {
        let reloaded = AdblockFilter::from_cache(&filter().to_cache()).unwrap();
        let judgement = judge(&reloaded, "https://ads.example/x.js", ResourceKind::Script);
        assert_eq!(judgement, Judgement::Block);
    }

    #[test]
    fn a_damaged_cache_is_refused() {
        let mut bytes = filter().to_cache();
        let middle = bytes.len() / 2;
        bytes[middle] ^= 0xff;
        assert!(AdblockFilter::from_cache(&bytes).is_err());
        assert!(AdblockFilter::from_cache(b"").is_err());
    }
}
