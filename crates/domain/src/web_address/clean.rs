//! Removing what follows people around from the links they share.

use super::host::host_of;
use super::site::site_of_host;

/// Families of parameters added by newsletters and advertising tools.
const TRACKING_PREFIXES: &[&str] = &["utm_", "hsa_", "matomo_", "mtm_", "piwik_", "pk_", "stm_"];

const TRACKING_NAMES: &[&str] = &[
    "__hsfp",
    "__hssc",
    "__hstc",
    "__s",
    "_branch_match_id",
    "_branch_referrer",
    "_ga",
    "_gl",
    "_hsenc",
    "_hsmi",
    "_openstat",
    "at_campaign",
    "at_medium",
    "ck_subscriber_id",
    "dclid",
    "epik",
    "fb_action_ids",
    "fb_action_types",
    "fb_source",
    "fbclid",
    "gad_campaignid",
    "gad_source",
    "gbraid",
    "gclid",
    "gclsrc",
    "hsctatracking",
    "igsh",
    "igshid",
    "irclickid",
    "li_fat_id",
    "mc_cid",
    "mc_eid",
    "mkt_tok",
    "msclkid",
    "oly_anon_id",
    "oly_enc_id",
    "rb_clickid",
    "s_cid",
    "srsltid",
    "ttclid",
    "twclid",
    "vero_conv",
    "vero_id",
    "wbraid",
    "wickedid",
    "xtor",
    "yclid",
    "ysclid",
];

/// Parameters that only mean "shared by" on one site. A trailing `*` stands for any ending.
const SITE_TRACKING: &[(&str, &str)] = &[
    (
        "amazon",
        "pd_rd_* pf_rd_* ref_ ref_src _encoding content-id qid sprefix",
    ),
    ("bing", "cvid form sk sp ghc"),
    (
        "google",
        "ei gs_lcp gs_lcrp sca_esv sclient ved uact sourceid",
    ),
    ("instagram", "hl img_index"),
    ("linkedin", "trk trackingid lipi refid"),
    ("spotify", "si"),
    ("tiktok", "_r _t is_from_webapp sender_device"),
    ("twitter", "s t ref_src ref_url"),
    ("x", "s t ref_src ref_url"),
    ("youtu", "si feature pp"),
    ("youtube", "si feature pp"),
];

/// The same link without tracking parameters, for "copy clean link". Everything else is kept
/// exactly as written, since the order and the encoding of parameters can matter to a site.
pub fn without_tracking(url: &str) -> String {
    let Some(host) = host_of(url) else {
        return url.to_owned();
    };
    let site = site_of_host(&host).split('.').next().unwrap_or_default();
    let site_names = SITE_TRACKING
        .iter()
        .find(|(name, _)| *name == site)
        .map_or("", |(_, names)| names);

    let (before_fragment, fragment) = split_at_mark(url, '#');
    let (base, query) = split_at_mark(before_fragment, '?');
    let mut clean = base.to_owned();
    if let Some(query) = query {
        push_kept(&mut clean, '?', query, site_names);
    }
    match fragment {
        // Some newsletters put their parameters after the `#`.
        Some(fragment) if fragment.contains('=') => push_kept(&mut clean, '#', fragment, ""),
        Some(fragment) => {
            clean.push('#');
            clean.push_str(fragment);
        }
        None => {}
    }
    clean
}

fn split_at_mark(text: &str, mark: char) -> (&str, Option<&str>) {
    text.split_once(mark)
        .map_or((text, None), |(before, after)| (before, Some(after)))
}

fn push_kept(clean: &mut String, mark: char, parameters: &str, site_names: &str) {
    let is_kept = |parameter: &&str| !is_tracking(parameter, site_names);
    let all: Vec<&str> = parameters.split('&').collect();
    let kept: Vec<&str> = all.iter().copied().filter(is_kept).collect();
    if kept.len() == all.len() || !kept.iter().all(|parameter| parameter.is_empty()) {
        clean.push(mark);
        clean.push_str(&kept.join("&"));
    }
}

fn is_tracking(parameter: &str, site_names: &str) -> bool {
    let name = parameter.split('=').next().unwrap_or_default();
    let name = name.to_ascii_lowercase();
    TRACKING_PREFIXES
        .iter()
        .any(|prefix| name.starts_with(prefix))
        || TRACKING_NAMES.contains(&name.as_str())
        || site_names
            .split_ascii_whitespace()
            .any(|pattern| match pattern.strip_suffix('*') {
                Some(prefix) => name.starts_with(prefix),
                None => name == pattern,
            })
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn tracking_parameters_are_removed_and_the_others_kept_as_written() {
        for (url, clean) in [
            (
                "https://example.com/a?utm_source=x&id=1&UTM_Medium=y",
                "https://example.com/a?id=1",
            ),
            ("https://example.com/?fbclid=abc", "https://example.com/"),
            (
                "https://example.com/?b=%20x+y&a&gclid=1#part",
                "https://example.com/?b=%20x+y&a#part",
            ),
            (
                "https://example.com/a#utm_source=rss&utm_medium=feed",
                "https://example.com/a",
            ),
            (
                "https://example.com/#a=1&b=2",
                "https://example.com/#a=1&b=2",
            ),
            ("https://example.com/?", "https://example.com/?"),
            (
                "https://example.com/?source=1",
                "https://example.com/?source=1",
            ),
        ] {
            assert_eq!(without_tracking(url), clean, "{url}");
        }
    }

    #[test]
    fn sharing_marks_are_removed_only_on_the_site_that_adds_them() {
        assert_eq!(
            without_tracking("https://www.youtube.com/watch?v=abc&si=xyz&t=42"),
            "https://www.youtube.com/watch?v=abc&t=42"
        );
        assert_eq!(
            without_tracking("https://youtu.be/abc?si=xyz"),
            "https://youtu.be/abc"
        );
        assert_eq!(
            without_tracking("https://www.amazon.co.uk/dp/B0?pf_rd_p=1&th=1"),
            "https://www.amazon.co.uk/dp/B0?th=1"
        );
        assert_eq!(
            without_tracking("https://example.com/?si=xyz&t=1"),
            "https://example.com/?si=xyz&t=1"
        );
    }

    #[test]
    fn what_is_not_a_web_address_is_left_alone() {
        for text in [
            "about:blank",
            "mailto:a@b.c?utm_source=x",
            "words?utm_source=1",
        ] {
            assert_eq!(without_tracking(text), text);
        }
    }

    proptest! {
        #[test]
        fn cleaning_twice_changes_nothing_more(
            query in "((utm_a|id|fbclid|t|)(=[a-z%]{0,4})?&){0,6}",
            fragment in "(#[a-z=&_]{0,8})?",
        ) {
            let once = without_tracking(&format!("https://example.com/p?{query}{fragment}"));
            prop_assert_eq!(without_tracking(&once), once.clone());
            prop_assert!(!once.contains("fbclid") && !once.contains("utm_a"));
        }
    }
}
