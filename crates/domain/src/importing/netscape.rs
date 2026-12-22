//! The bookmark HTML of the nineties, still the one format every browser reads and writes.
//!
//! Folders are a heading followed by a list: `<DT><H3>Name</H3><DL><p>…</DL>`. Most tags are
//! never closed, so the structure is rebuilt from the lists alone.

use super::node::{Budget, MAX_DEPTH, folder, link};
use super::{ImportedData, ImportedNode};
use crate::markup::{Tag, Token, decode_entities, escape, tokens};
use std::fmt::Write;

/// A list being read. Without a name, its content belongs to the list around it.
#[derive(Debug, Default)]
struct List {
    name: Option<String>,
    nodes: Vec<ImportedNode>,
}

/// The element whose text is being read.
#[derive(Debug)]
enum Subject {
    Heading { is_bar: bool },
    Link { url: String },
}

#[derive(Debug)]
struct Outline {
    /// The first one is the document; there is always one.
    outer: List,
    open: Vec<List>,
    /// Lists opened beyond the deepest level, whose content is left out.
    too_deep: usize,
    /// Name of the list about to open.
    announced: Option<String>,
    subject: Option<(Subject, String)>,
    budget: Budget,
}

pub(super) fn parse(html: &str) -> Option<ImportedData> {
    let mut outline = Outline {
        outer: List::default(),
        open: Vec::new(),
        too_deep: 0,
        announced: None,
        subject: None,
        budget: Budget::new(),
    };
    let mut recognised = false;
    for token in tokens(html) {
        match token {
            Token::Text(text) => {
                if let Some((_, content)) = &mut outline.subject {
                    content.push_str(text);
                }
            }
            Token::Open(tag) if tag.is("dl") => {
                recognised = true;
                outline.open_list();
            }
            Token::Open(tag) => outline.open_element(&tag),
            Token::Close(name) if name.eq_ignore_ascii_case("dl") => outline.close_list(),
            Token::Close(name) if ["h3", "a"].iter().any(|e| name.eq_ignore_ascii_case(e)) => {
                outline.finish_subject();
            }
            Token::Close(_) => {}
        }
    }
    recognised.then(|| ImportedData {
        bookmarks: outline.finish(),
        ..ImportedData::default()
    })
}

impl Outline {
    fn open_element(&mut self, tag: &Tag<'_>) {
        let attribute = |name| tag.attribute(name).unwrap_or_default();
        let subject = if tag.is("h3") {
            let is_bar = attribute("personal_toolbar_folder").eq_ignore_ascii_case("true");
            Subject::Heading { is_bar }
        } else if tag.is("a") {
            Subject::Link {
                url: attribute("href"),
            }
        } else {
            return;
        };
        self.finish_subject();
        self.subject = Some((subject, String::new()));
    }

    fn finish_subject(&mut self) {
        let Some((subject, text)) = self.subject.take() else {
            return;
        };
        let text = decode_entities(&text);
        match subject {
            // The bar of the other browser is not a folder the user made.
            Subject::Heading { is_bar } => self.announced = (!is_bar).then_some(text),
            Subject::Link { url } => {
                if let Some(link) = link(&text, &url) {
                    self.add(link);
                }
            }
        }
    }

    fn add(&mut self, node: ImportedNode) {
        if self.too_deep == 0 && self.budget.spend() {
            self.innermost().nodes.push(node);
        }
    }

    fn innermost(&mut self) -> &mut List {
        self.open.last_mut().unwrap_or(&mut self.outer)
    }

    fn open_list(&mut self) {
        self.finish_subject();
        let name = self.announced.take();
        if self.too_deep > 0 || self.open.len() > MAX_DEPTH {
            self.too_deep += 1;
        } else {
            self.open.push(List {
                name,
                nodes: Vec::new(),
            });
        }
    }

    fn close_list(&mut self) {
        self.finish_subject();
        self.announced = None;
        if self.too_deep > 0 {
            self.too_deep -= 1;
            return;
        }
        if let Some(list) = self.open.pop() {
            match list.name {
                Some(name) => self.add(folder(&name, list.nodes)),
                None => self.innermost().nodes.extend(list.nodes),
            }
        }
    }

    fn finish(mut self) -> Vec<ImportedNode> {
        self.too_deep = 0;
        // A file cut short still has something to give.
        self.finish_subject();
        while !self.open.is_empty() {
            self.close_list();
        }
        self.outer.nodes
    }
}

const HEADER: &str = "<!DOCTYPE NETSCAPE-Bookmark-file-1>\n\
    <META HTTP-EQUIV=\"Content-Type\" CONTENT=\"text/html; charset=UTF-8\">\n\
    <TITLE>Bookmarks</TITLE>\n\
    <H1>Bookmarks</H1>\n";

/// Writes bookmarks and pinned tabs as a file any browser can import. Each space becomes a
/// folder. The format has no place for history.
pub fn export_bookmarks_html(data: &ImportedData) -> String {
    let mut html = String::from(HEADER);
    html.push_str("<DL><p>\n");
    for space in &data.spaces {
        write_folder(&mut html, &space.name, &space.pinned, 1);
    }
    write_nodes(&mut html, &data.bookmarks, 1);
    html.push_str("</DL><p>\n");
    html
}

fn write_nodes(html: &mut String, nodes: &[ImportedNode], depth: usize) {
    for node in nodes {
        match node {
            ImportedNode::Link { title, url } => {
                let (indent, url, title) = ("    ".repeat(depth), escape(url), escape(title));
                // Writing to a string cannot fail.
                let _ = writeln!(html, "{indent}<DT><A HREF=\"{url}\">{title}</A>");
            }
            ImportedNode::Folder { name, children } => write_folder(html, name, children, depth),
        }
    }
}

fn write_folder(html: &mut String, name: &str, children: &[ImportedNode], depth: usize) {
    let (indent, name) = ("    ".repeat(depth), escape(name));
    let _ = writeln!(html, "{indent}<DT><H3>{name}</H3>\n{indent}<DL><p>");
    write_nodes(html, children, depth + 1);
    let _ = writeln!(html, "{indent}</DL><p>");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_belongs_to_the_heading_before_it_even_when_it_is_not_closed() {
        let file = "<!DOCTYPE NETSCAPE-Bookmark-file-1><DL>\
            <DT><H3>Garden<DL><DT><A HREF=\"https://example.com/\">Roses</A></DL></DL>";
        let ImportedData { bookmarks, .. } = parse(file).unwrap();
        let [ImportedNode::Folder { name, children }] = bookmarks.as_slice() else {
            panic!("not a folder: {bookmarks:?}");
        };
        assert_eq!((name.as_str(), children.len()), ("Garden", 1));
    }
}
