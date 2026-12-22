//! What every format shares: which links are kept, and how much of a file is.

use super::ImportedNode;
use crate::markup::one_line;
use url::Url;

/// Deeper folders are left out. Nobody nests that much; a damaged file can.
pub(super) const MAX_DEPTH: usize = 40;
const MAX_NODES: usize = 100_000;

/// How many links and folders may still be read. Protects from files that repeat themselves.
#[derive(Debug)]
pub(super) struct Budget(usize);

impl Budget {
    pub(super) fn new() -> Self {
        Self(MAX_NODES)
    }

    /// Whether one more node may be read.
    pub(super) fn spend(&mut self) -> bool {
        self.0 = self.0.saturating_sub(1);
        self.0 > 0
    }
}

/// A link, unless it is one no tab could open: scripts, pages of the other browser, queries.
pub(super) fn link(title: &str, url: &str) -> Option<ImportedNode> {
    let url = Url::parse(url.trim())
        .ok()
        .filter(|url| matches!(url.scheme(), "http" | "https" | "file"))?;
    let title = one_line(title);
    Some(ImportedNode::Link {
        title: if title.is_empty() {
            url.to_string()
        } else {
            title
        },
        url: url.into(),
    })
}

pub(super) fn folder(name: &str, children: Vec<ImportedNode>) -> ImportedNode {
    ImportedNode::Folder {
        name: one_line(name),
        children,
    }
}
