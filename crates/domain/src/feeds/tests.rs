use super::*;
use proptest::prelude::*;

const ADDRESS: &str = "https://example.com/feeds/main.xml";

fn read(xml: &str) -> Feed {
    parse_feed(xml.as_bytes(), ADDRESS).unwrap()
}

/// `title -> url` for each entry.
fn rows(feed: &Feed) -> Vec<String> {
    let row = |entry: &FeedEntry| format!("{} -> {}", entry.title, entry.url);
    feed.entries.iter().map(row).collect()
}

fn rss(items: &str) -> String {
    format!("<rss version=\"2.0\"><channel><title>News</title>{items}</channel></rss>")
}

#[test]
fn reads_rss_2() {
    let feed = read(
        r#"<?xml version="1.0"?>
        <rss version="2.0" xmlns:media="http://search.yahoo.com/mrss/"><channel>
          <title>The Daily Dawn</title>
          <image><title>Logo</title><url>https://example.com/logo.png</url></image>
          <item>
            <media:title>Not this one</media:title>
            <title>First light</title>
            <link>https://example.com/first</link>
            <media:content><media:title>Nor this one</media:title></media:content>
          </item>
          <item><title><![CDATA[Fish & <b>chips</b>]]></title><link>/second?a=1&amp;b=2</link></item>
        </channel></rss>"#,
    );
    assert_eq!(feed.title, "The Daily Dawn");
    assert_eq!(
        rows(&feed),
        [
            "First light -> https://example.com/first",
            "Fish & chips -> https://example.com/second?a=1&b=2",
        ]
    );
}

#[test]
fn reads_rss_1_where_items_follow_the_channel() {
    let feed = read(
        r#"<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#" xmlns="http://purl.org/rss/1.0/">
          <image><title>Logo</title></image>
          <channel rdf:about="https://example.com/"><title>Old news</title></channel>
          <item rdf:about="https://example.com/a"><title>A</title><link>https://example.com/a</link></item>
        </rdf:RDF>"#,
    );
    assert_eq!(feed.title, "Old news");
    assert_eq!(rows(&feed), ["A -> https://example.com/a"]);
}

#[test]
fn the_title_of_a_feed_is_the_one_of_its_channel() {
    let late = read("<rss><channel><link>/</link><title>News</title></channel></rss>");
    assert_eq!(late.title, "News");
    let untitled = read(
        r#"<rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#" xmlns="http://purl.org/rss/1.0/">
          <channel><link>https://example.com/</link></channel>
          <image><title>Logo</title></image>
        </rdf:RDF>"#,
    );
    assert_eq!(untitled.title, "example.com");
}

#[test]
fn reads_atom_with_or_without_a_prefix() {
    let atom = r#"<feed xmlns="http://www.w3.org/2005/Atom" xml:base="https://example.org/blog/">
          <title type="text">Notes</title>
          <link rel="self" href="https://example.org/atom.xml"/>
          <author><name>Ada</name></author>
          <entry>
            <source><title>Elsewhere</title></source>
            <title type="html">Caf&amp;eacute; &lt;em&gt;noir&lt;/em&gt;</title>
            <link rel="edit" href="https://example.org/edit/1"/>
            <link href="one"/>
          </entry>
          <entry><title type="xhtml"><div>Two <b>words</b></div></title><link rel="alternate" href="/two"/></entry>
          <entry><title>The &lt;b&gt; tag</title><link href="three"/></entry>
        </feed>"#;
    let expected = [
        "Café noir -> https://example.org/blog/one",
        "Two words -> https://example.org/two",
        "The <b> tag -> https://example.org/blog/three",
    ];
    let prefixed = atom
        .replace("</", "</atom:")
        .replace("xmlns=", "xmlns:atom=");
    let prefixed = [
        "feed", "title", "link", "author", "name", "entry", "source", "div", "b>",
    ]
    .iter()
    .fold(prefixed, |xml, name| {
        xml.replace(&format!("<{name}"), &format!("<atom:{name}"))
    });
    for xml in [atom, &prefixed] {
        let feed = read(xml);
        assert_eq!(feed.title, "Notes");
        assert_eq!(rows(&feed), expected);
    }
}

#[test]
fn an_identifier_replaces_a_missing_link_when_it_is_an_address() {
    let feed = read(&rss(
        "<item><title>A</title><guid>https://example.com/a</guid></item>\
         <item><title>B</title><guid isPermaLink=\"false\">https://example.com/b</guid></item>\
         <item><title>C</title><guid>42</guid></item>",
    ));
    assert_eq!(rows(&feed), ["A -> https://example.com/a"]);
}

#[test]
fn an_entry_without_a_title_shows_its_first_words_or_its_address() {
    let long = "word ".repeat(60);
    let feed = read(&rss(&format!(
        "<item><link>/a</link><description>&lt;p&gt;Good &lt;b&gt;morning&lt;/b&gt;&lt;/p&gt;</description></item>\
         <item><link>/b</link><description>{long}</description></item>\
         <item><link>/c</link></item>",
    )));
    assert_eq!(feed.entries[0].title, "Good morning");
    assert!(feed.entries[1].title.ends_with("word…") && feed.entries[1].title.len() < 110);
    assert_eq!(feed.entries[2].title, "https://example.com/c");
}

#[test]
fn entries_that_lead_nowhere_or_twice_to_the_same_place_are_left_out() {
    let feed = read(&rss("<item><title>A</title><link>/a</link></item>\
         <item><title>Again</title><link>/a</link></item>\
         <item><title>None</title></item>\
         <item><title>Script</title><link>javascript:alert(1)</link></item>\
         <item><title>File</title><link>file:///etc/passwd</link></item>"));
    assert_eq!(rows(&feed), ["A -> https://example.com/a"]);
}

#[test]
fn a_feed_without_a_title_is_named_after_its_site() {
    let feed = read("<rss><channel></channel></rss>");
    assert_eq!(
        (feed.title.as_str(), feed.entries.len()),
        ("example.com", 0)
    );
}

#[test]
fn an_endless_title_can_be_cut_in_the_middle_of_a_letter() {
    for start in ["", "a"] {
        let title = format!("{start}{}", "é".repeat(20_000));
        let feed = read(&format!(
            "<rss><channel><title>{title}</title></channel></rss>"
        ));
        assert_eq!(feed.title.chars().count(), 300);
        assert!(feed.title.ends_with("é…"));
    }
}

#[test]
fn an_unescaped_ampersand_does_not_spoil_a_feed() {
    let feed = read(&rss(
        "<item><title>R&D & co</title><link>/a?b&c</link></item>",
    ));
    assert_eq!(rows(&feed), ["R&D & co -> https://example.com/a?b&c"]);
}

#[test]
fn declared_entities_are_never_expanded() {
    let bomb = r#"<?xml version="1.0"?><!DOCTYPE rss [
        <!ENTITY a "aaaaaaaaaa"><!ENTITY b "&a;&a;&a;&a;&a;&a;&a;&a;&a;&a;">
        <!ENTITY c SYSTEM "file:///etc/passwd">
      ]><rss><channel><title>&b;&c;</title></channel></rss>"#;
    assert_eq!(read(bomb).title, "&b;&c;");
}

#[test]
fn the_number_of_entries_and_the_length_of_titles_are_bounded() {
    let title = "é".repeat(1_000);
    let items: Vec<_> = (0..500)
        .map(|index| format!("<item><title>{title}</title><link>/{index}</link></item>"))
        .collect();
    let feed = read(&rss(&items.concat()));
    assert_eq!(feed.entries.len(), reader::MAX_ENTRIES);
    assert!(
        feed.entries
            .iter()
            .all(|entry| entry.title.chars().count() <= 300)
    );
}

#[test]
fn a_document_too_large_is_refused_before_being_read() {
    let bytes = vec![b' '; MAX_DOCUMENT_BYTES + 1];
    assert_eq!(parse_feed(&bytes, ADDRESS), Err(FeedError::TooLarge));
}

#[test]
fn what_is_not_a_feed_is_told_apart_from_a_damaged_one() {
    for text in [
        "",
        "hello",
        "{}",
        "<html><head></head></html>",
        "<a",
        "</rss>",
    ] {
        assert_eq!(
            parse_feed(text.as_bytes(), ADDRESS),
            Err(FeedError::NotAFeed),
            "{text}"
        );
    }
    let deep = format!("<rss>{}", "<a>".repeat(1_000));
    for text in [
        "<rss><channel>",
        "<rss><channel></rss>",
        "<feed><entry",
        &deep,
    ] {
        assert_eq!(
            parse_feed(text.as_bytes(), ADDRESS),
            Err(FeedError::Malformed)
        );
    }
}

proptest! {
    #[test]
    fn a_soup_of_feed_pieces_never_panics(
        pieces in proptest::collection::vec(proptest::sample::select(vec![
            "<rss>", "</rss>", "<channel>", "</channel>", "<item>", "</item>", "<title>",
            "</title>", "<link>", "</link>", "<link href='x'/>", "<feed>", "</feed>", "<entry>",
            "</entry>", "<guid>", "</guid>", "<description>", "</description>", "&amp;", "&#x0;",
            "&", "<![CDATA[", "]]>", "<!--", "-->", "é", "/a", "<", ">", "\"", "xml:base='",
        ]), 0..40),
        root in proptest::sample::select(vec!["", "<rss>", "<rss><channel>", "<feed>"]),
    ) {
        let xml = format!("{root}{}", pieces.concat());
        if let Ok(feed) = parse_feed(xml.as_bytes(), ADDRESS) {
            prop_assert!(!feed.title.is_empty());
            for entry in feed.entries {
                prop_assert!(!entry.title.is_empty());
                prop_assert!(entry.url.starts_with("http"));
            }
        }
    }

    #[test]
    fn arbitrary_bytes_never_panic(bytes in any::<Vec<u8>>(), address in any::<String>()) {
        prop_assert!(parse_feed(&bytes, &address).is_err());
    }

    #[test]
    fn a_title_comes_out_as_it_was_written(title in "[^\\p{C}<>&\\p{Z}]{1,20}") {
        let xml = rss(&format!("<item><title>{title}</title><link>/a</link></item>"));
        prop_assert_eq!(&read(&xml).entries[0].title, &title);
    }
}
