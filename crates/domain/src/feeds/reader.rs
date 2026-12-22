//! Reading RSS and Atom in one pass, without building a tree.
//!
//! The XML reader never expands declared entities, so a tiny document cannot unfold into a huge
//! one: references it does not know stay as they are written.

use super::text::{plain_text, shortened};
use super::{Feed, FeedEntry, FeedError};
use crate::markup::{decode_entities, one_line};
use quick_xml::Reader;
use quick_xml::events::{BytesStart, Event};
use std::collections::BTreeSet;
use url::Url;

/// More rows than a folder can usefully hold.
pub(super) const MAX_ENTRIES: usize = 200;
const MAX_DEPTH: usize = 100;
/// Articles can be whole books; only their first words are of interest.
const MAX_CAPTURE_BYTES: usize = 8 * 1024;
/// For entries without a title, as in microblogs.
const EXCERPT_CHARS: usize = 100;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Format {
    /// RSS 0.9x and 2.0.
    Rss,
    /// RSS 0.90 and 1.0, where entries sit next to the channel.
    Rdf,
    Atom,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Field {
    Title,
    Link,
    /// An identifier that is also an address, unless told otherwise.
    Permalink,
    Summary,
}

/// The text of an element being read.
#[derive(Debug)]
struct Capture {
    field: Field,
    depth: usize,
    /// The text is itself HTML, written with escaped tags.
    is_html: bool,
    text: String,
}

/// An entry being read.
#[derive(Debug, Default)]
struct Draft {
    depth: usize,
    base: Option<Url>,
    title: String,
    link: String,
    permalink: String,
    excerpt: String,
}

struct FeedReader {
    format: Format,
    /// Namespace prefix of the root. Elements of extensions, such as `media:title`, have others.
    prefix: Option<Vec<u8>>,
    base: Option<Url>,
    depth: usize,
    in_channel: bool,
    title: String,
    entry: Option<Draft>,
    capture: Option<Capture>,
    entries: Vec<FeedEntry>,
    seen: BTreeSet<String>,
}

pub(super) fn read(xml: &str, address: &str) -> Result<Feed, FeedError> {
    let mut xml_reader = Reader::from_str(xml);
    let config = xml_reader.config_mut();
    config.expand_empty_elements = true;
    // Unescaped ampersands are the most common mistake, and a harmless one.
    config.allow_dangling_amp = true;

    let mut feed: Option<FeedReader> = None;
    loop {
        let event = xml_reader.read_event().map_err(|_| match feed {
            // Text that is not XML at all is not a damaged feed.
            None => FeedError::NotAFeed,
            Some(_) => FeedError::Malformed,
        })?;
        let Some(reader) = &mut feed else {
            match event {
                Event::Start(root) => feed = Some(FeedReader::new(&root, address)?),
                Event::Eof => return Err(FeedError::NotAFeed),
                _ => {}
            }
            continue;
        };
        match event {
            Event::Start(element) => reader.open(&element)?,
            Event::End(_) => reader.close(),
            Event::Text(text) => reader.append(&utf8(&text)),
            Event::CData(text) => reader.append(&utf8(&text)),
            Event::GeneralRef(name) => {
                reader.append(&decode_entities(&format!("&{};", utf8(&name))));
            }
            Event::Eof if reader.depth > 0 => return Err(FeedError::Malformed),
            Event::Eof => break,
            Event::Empty(_)
            | Event::Comment(_)
            | Event::Decl(_)
            | Event::PI(_)
            | Event::DocType(_) => {}
        }
        if reader.entries.len() >= MAX_ENTRIES {
            break;
        }
    }
    feed.map(|reader| reader.finish(address))
        .ok_or(FeedError::NotAFeed)
}

impl FeedReader {
    fn new(root: &BytesStart<'_>, address: &str) -> Result<Self, FeedError> {
        let format = match root.local_name().as_ref() {
            b"rss" => Format::Rss,
            b"RDF" => Format::Rdf,
            b"feed" => Format::Atom,
            _ => return Err(FeedError::NotAFeed),
        };
        let prefix = root.name().prefix().map(|prefix| prefix.as_ref().to_vec());
        let address = Url::parse(address).ok();
        Ok(Self {
            format,
            prefix: prefix.filter(|_| format == Format::Atom),
            base: rebased(address.as_ref(), root).or(address),
            depth: 1,
            in_channel: format == Format::Atom,
            title: String::new(),
            entry: None,
            capture: None,
            entries: Vec::new(),
            seen: BTreeSet::new(),
        })
    }

    fn open(&mut self, element: &BytesStart<'_>) -> Result<(), FeedError> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return Err(FeedError::Malformed);
        }
        let name = element.name();
        let prefix = name.prefix();
        let foreign = prefix.as_ref().map(AsRef::as_ref) != self.prefix.as_deref();
        // Within a captured element, tags are formatting: only their text matters.
        if self.capture.is_some() || foreign {
            return Ok(());
        }
        let local = name.local_name();
        let field = match (self.format, local.as_ref()) {
            (Format::Rss | Format::Rdf, b"channel") => {
                self.in_channel = true;
                return Ok(());
            }
            (Format::Rss | Format::Rdf, b"item") | (Format::Atom, b"entry") => {
                self.begin_entry(element);
                return Ok(());
            }
            (Format::Atom, b"link") => {
                self.atom_link(element);
                return Ok(());
            }
            (_, b"title") => Field::Title,
            (Format::Rss | Format::Rdf, b"link") => Field::Link,
            (Format::Rss, b"guid") if attribute(element, b"isPermaLink") != "false" => {
                Field::Permalink
            }
            (Format::Rss | Format::Rdf, b"description")
            | (Format::Atom, b"summary" | b"content") => Field::Summary,
            _ => return Ok(()),
        };
        if self.expects(field) {
            // RSS never said whether titles are text or HTML, and both exist.
            let is_html = self.format != Format::Atom || attribute(element, b"type") == "html";
            self.capture = Some(Capture {
                field,
                depth: self.depth,
                is_html,
                text: String::new(),
            });
        }
        Ok(())
    }

    /// Whether an element met here describes the current entry or, for a title, the feed.
    fn expects(&self, field: Field) -> bool {
        if let Some(entry) = &self.entry {
            return self.depth == entry.depth + 1;
        }
        let depth = if self.format == Format::Atom { 2 } else { 3 };
        field == Field::Title && self.in_channel && self.depth == depth
    }

    fn begin_entry(&mut self, element: &BytesStart<'_>) {
        if self.entry.is_none() {
            self.entry = Some(Draft {
                depth: self.depth,
                base: rebased(self.base.as_ref(), element).or_else(|| self.base.clone()),
                ..Draft::default()
            });
        }
    }

    fn atom_link(&mut self, element: &BytesStart<'_>) {
        let relation = attribute(element, b"rel");
        if let Some(entry) = &mut self.entry
            && entry.link.is_empty()
            && self.depth == entry.depth + 1
            && matches!(relation.as_str(), "" | "alternate")
        {
            entry.link = attribute(element, b"href");
        }
    }

    fn append(&mut self, text: &str) {
        if let Some(capture) = &mut self.capture
            && capture.text.len() < MAX_CAPTURE_BYTES
        {
            let mut end = text.len().min(MAX_CAPTURE_BYTES);
            while !text.is_char_boundary(end) {
                end -= 1;
            }
            capture.text.push_str(&text[..end]);
        }
    }

    fn close(&mut self) {
        if let Some(capture) = self.capture.take_if(|capture| capture.depth == self.depth) {
            self.store(&capture);
        }
        if let Some(entry) = self.entry.take_if(|entry| entry.depth == self.depth) {
            self.finish_entry(entry);
        }
        self.depth -= 1;
        if self.depth == 1 && self.format != Format::Atom {
            self.in_channel = false;
        }
    }

    fn store(&mut self, capture: &Capture) {
        let text = if capture.is_html {
            plain_text(&capture.text)
        } else {
            shortened(&one_line(&capture.text), super::text::MAX_TITLE_CHARS)
        };
        let slot = match (&mut self.entry, capture.field) {
            (Some(entry), Field::Title) => &mut entry.title,
            (Some(entry), Field::Link) => &mut entry.link,
            (Some(entry), Field::Permalink) => &mut entry.permalink,
            (Some(entry), Field::Summary) => &mut entry.excerpt,
            (None, Field::Title) => &mut self.title,
            (None, _) => return,
        };
        if slot.is_empty() {
            *slot = match capture.field {
                Field::Title => text,
                Field::Summary => shortened(&text, EXCERPT_CHARS),
                // Addresses are never HTML, and must not be shortened.
                Field::Link | Field::Permalink => capture.text.trim().to_owned(),
            };
        }
    }

    /// Keeps an entry when it leads somewhere new.
    fn finish_entry(&mut self, entry: Draft) {
        let base = entry.base.as_ref();
        let Some(url) =
            web_address(base, &entry.link).or_else(|| web_address(None, &entry.permalink))
        else {
            return;
        };
        if self.seen.insert(url.clone()) {
            let title = [entry.title, entry.excerpt]
                .into_iter()
                .find(|text| !text.is_empty())
                .unwrap_or_else(|| url.clone());
            self.entries.push(FeedEntry { title, url });
        }
    }

    fn finish(self, address: &str) -> Feed {
        let title = if self.title.is_empty() {
            // The folder needs a name: the site is the best one left.
            crate::web_address::host_of(address).unwrap_or_else(|| address.to_owned())
        } else {
            self.title
        };
        Feed {
            title,
            entries: self.entries,
        }
    }
}

/// An absolute http(s) address, or `None`: a feed has no business opening anything else.
pub(super) fn web_address(base: Option<&Url>, link: &str) -> Option<String> {
    let link = link.trim();
    if link.is_empty() {
        return None;
    }
    let url = match base {
        Some(base) => base.join(link),
        None => Url::parse(link),
    };
    url.ok()
        .filter(|url| matches!(url.scheme(), "http" | "https"))
        .map(String::from)
}

/// The base an element declares for the links in it.
fn rebased(base: Option<&Url>, element: &BytesStart<'_>) -> Option<Url> {
    let declared = attribute(element, b"xml:base");
    web_address(base, &declared).and_then(|url| Url::parse(&url).ok())
}

/// The decoded value of an attribute, empty when it is missing.
fn attribute(element: &BytesStart<'_>, name: &[u8]) -> String {
    element
        .attributes()
        .with_checks(false)
        .flatten()
        .find(|attribute| attribute.key.as_ref() == name)
        .map(|attribute| decode_entities(&utf8(&attribute.value)))
        .unwrap_or_default()
}

fn utf8(bytes: &[u8]) -> std::borrow::Cow<'_, str> {
    String::from_utf8_lossy(bytes)
}
