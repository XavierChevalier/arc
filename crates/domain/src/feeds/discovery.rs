//! Finding the feeds a page announces in its head.

use super::reader::web_address;
use super::text::plain_text;
use crate::markup::{Tag, Token, tokens};
use url::Url;

/// Heads are short; what comes later is not worth the time.
const MAX_HEAD_BYTES: usize = 512 * 1024;
const MAX_LINKS: usize = 20;

/// A feed the user could follow.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FeedLink {
    /// Empty when the page gives none.
    pub title: String,
    pub url: String,
}

/// The feeds announced by the page at `address`, in order, without duplicates.
pub fn discover_feeds(html: &str, address: &str) -> Vec<FeedLink> {
    let mut end = html.len().min(MAX_HEAD_BYTES);
    while !html.is_char_boundary(end) {
        end -= 1;
    }
    let mut base = Url::parse(address).ok();
    let mut links: Vec<FeedLink> = Vec::new();
    for token in tokens(&html[..end]) {
        match token {
            Token::Open(tag) if tag.is("body") => break,
            Token::Close(name) if name.eq_ignore_ascii_case("head") => break,
            Token::Open(tag) if tag.is("base") => {
                let href = tag.attribute("href").unwrap_or_default();
                let declared = web_address(base.as_ref(), &href);
                base = declared.and_then(|url| Url::parse(&url).ok()).or(base);
            }
            Token::Open(tag) if tag.is("link") && announces_feed(&tag) => {
                let href = tag.attribute("href").unwrap_or_default();
                if let Some(url) = web_address(base.as_ref(), &href)
                    && links.iter().all(|link| link.url != url)
                {
                    let title = plain_text(&tag.attribute("title").unwrap_or_default());
                    links.push(FeedLink { title, url });
                }
            }
            _ => {}
        }
        if links.len() >= MAX_LINKS {
            break;
        }
    }
    links
}

fn announces_feed(tag: &Tag<'_>) -> bool {
    let relations = tag.attribute("rel").unwrap_or_default().to_lowercase();
    let mut relations = relations.split_ascii_whitespace();
    let kind = tag.attribute("type").unwrap_or_default().to_lowercase();
    let kind = kind.split(';').next().unwrap_or_default().trim();
    relations.any(|relation| relation == "alternate")
        && matches!(
            kind,
            "application/rss+xml" | "application/atom+xml" | "application/rdf+xml"
        )
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    const PAGE: &str = "https://example.com/blog/post";

    fn found(html: &str) -> Vec<(String, String)> {
        discover_feeds(html, PAGE)
            .into_iter()
            .map(|link| (link.title, link.url))
            .collect()
    }

    fn pair(title: &str, url: &str) -> (String, String) {
        (title.into(), url.into())
    }

    #[test]
    fn announced_feeds_are_found_and_resolved() {
        let html = r#"<!doctype html><html><head><title>Blog</title>
            <link rel="stylesheet" href="a.css">
            <LINK REL="alternate" TYPE="application/rss+xml" title="News &amp; more" href="/rss">
            <link href="atom.xml" type="application/atom+xml; charset=utf-8" rel="feed alternate">
            </head><body>"#;
        assert_eq!(
            found(html),
            [
                pair("News & more", "https://example.com/rss"),
                pair("", "https://example.com/blog/atom.xml"),
            ]
        );
    }

    #[test]
    fn links_follow_the_base_of_the_page() {
        let html = r#"<base href="https://cdn.example.com/x/"><link rel=alternate type=application/rss+xml href=rss>"#;
        assert_eq!(found(html), [pair("", "https://cdn.example.com/x/rss")]);
    }

    #[test]
    fn translations_and_other_alternates_are_not_feeds() {
        let html = r#"<link rel="alternate" hreflang="fr" href="/fr">
            <link rel="alternate" type="application/json" href="/oembed">
            <link rel="preload" type="application/rss+xml" href="/rss">"#;
        assert_eq!(found(html), []);
    }

    #[test]
    fn only_the_head_is_searched_and_scripts_do_not_count() {
        let link = r#"<link rel="alternate" type="application/rss+xml" href="/rss">"#;
        assert_eq!(found(&format!("<head></head>{link}")), []);
        assert_eq!(found(&format!("<body>{link}")), []);
        assert_eq!(found(&format!("<script>'{link}'</script>")), []);
    }

    #[test]
    fn a_huge_page_can_be_cut_in_the_middle_of_a_letter() {
        let link = r#"<link rel="alternate" type="application/rss+xml" href="/rss">"#;
        for shift in ["", "a"] {
            let html = format!("{link}{shift}{}", "é".repeat(MAX_HEAD_BYTES));
            assert_eq!(found(&html), [pair("", "https://example.com/rss")]);
        }
    }

    #[test]
    fn a_feed_is_listed_once_and_only_if_it_is_on_the_web() {
        let link = |href| format!("<link rel=alternate type=application/rss+xml href='{href}'>");
        let html = [
            link("/rss"),
            link("/rss#top"),
            link("/rss"),
            link("data:,x"),
            link(""),
        ];
        let urls: Vec<_> = found(&html.concat())
            .into_iter()
            .map(|(_, url)| url)
            .collect();
        assert_eq!(
            urls,
            ["https://example.com/rss", "https://example.com/rss#top"]
        );
    }

    proptest! {
        #[test]
        fn arbitrary_pages_never_panic(
            html in "(<link |rel=alternate |type=application/rss.xml |href=|\"|'|>|<base |é|/){0,30}",
            address in any::<String>(),
        ) {
            prop_assert!(discover_feeds(&html, &address).len() <= MAX_LINKS);
        }
    }
}
