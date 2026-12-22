//! What a page says to assistive technologies, such as the readers of screens.
//!
//! Chromium describes each document of a page apart, then what changes in them. The documents of
//! frames are put back where the frames are, and what comes out is what `accesskit` expects: every
//! node has one parent, and names only children that exist. Its consumers stop the program
//! otherwise, whatever Chromium said.

mod actions;
mod describe;
mod document;
mod place;
mod report;
mod roles;
mod tell;

use crate::locks::lock;
use crate::page::Page;
use accesskit::{Node, NodeId, Vec2};
use document::Document;
use report::{Move, Report};
use std::collections::HashMap;

/// Nodes of pages are numbered from here.
const OURS: u64 = 1 << 63;
/// Documents without a frame that are kept: a frame may be described after its content.
const ORPHANS: usize = 16;
/// What we hold in the page is let go with this name.
pub(crate) const GROUP: &str = "access";

/// How much of a page is wanted.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Telling {
    /// To someone who knows nothing of it yet.
    Everything,
    /// Since the last time.
    Changes,
}

/// A page, or what changed in it, in the coordinates of the page.
#[derive(Clone, Debug, PartialEq)]
pub struct PageDescription {
    pub root: NodeId,
    pub nodes: Vec<(NodeId, Node)>,
    /// What has the focus inside the page: the root when nothing else has it.
    pub focus: NodeId,
}

/// A node, wherever it is in the page.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
struct Key {
    document: u32,
    node: i64,
}

impl Key {
    fn id(self) -> NodeId {
        let [.., a, b, c, d] = self.node.to_be_bytes();
        let node = u32::from_be_bytes([a, b, c, d]);
        NodeId(OURS | (u64::from(self.document & 0x7fff_ffff) << 32) | u64::from(node))
    }
}

/// The content of a page, as Chromium described it so far.
#[derive(Debug, Default)]
pub(crate) struct Access {
    documents: HashMap<u32, Document>,
    names: HashMap<String, u32>,
    /// The document of the page itself.
    main: Option<u32>,
    /// Name of the document that has the focus.
    focused: String,
    /// Something was said since the last time it was told.
    has_heard: bool,
    /// The node that shows each framed document.
    owners: HashMap<u32, Key>,
    /// The nodes that were told, with the children they were given.
    told: HashMap<Key, Vec<Key>>,
    told_focus: Option<NodeId>,
    told_root: Option<Key>,
    told_scale: Option<f64>,
}

impl Access {
    /// `number` gives a number no document had before, in any page.
    pub(crate) fn hear(&mut self, json: &[u8], number: impl FnOnce() -> u32) {
        let report: Report = match serde_json::from_slice(json) {
            Ok(report) => report,
            Err(error) => {
                tracing::warn!(%error, "the description of a page cannot be read");
                return;
            }
        };
        let document = *self.names.entry(report.ax_tree_id).or_insert_with(number);
        for update in report.updates {
            self.has_heard = true;
            let about = update.tree_data.as_ref();
            let is_main = about.is_some_and(|about| about.parent_tree_id.is_empty());
            if let Some(about) = about.filter(|_| is_main) {
                self.focused.clone_from(&about.focused_tree_id);
            }
            self.documents.entry(document).or_default().update(update);
            if is_main && self.main != Some(document) {
                self.forget_page_before(document);
                self.main = Some(document);
            }
        }
        self.join_frames();
    }

    /// Things changed place, and nothing else.
    fn hear_moves(&mut self, json: &[u8]) {
        let moves: Vec<Move> = match serde_json::from_slice(json) {
            Ok(moves) => moves,
            Err(error) => {
                tracing::warn!(%error, "the places of a page cannot be read");
                return;
            }
        };
        for moved in moves {
            let document = self.names.get(&moved.ax_tree_id);
            if let Some(document) = document.and_then(|number| self.documents.get_mut(number)) {
                document.move_node(moved.id, &moved.new_location);
            }
        }
    }

    /// Something was scrolled. Frames in another process count their nodes apart: `here` tells
    /// those of the page itself.
    pub(crate) fn scroll(&mut self, here: bool, node: i64, to: Vec2) {
        let main = self.main;
        let mut candidates: Vec<_> = self
            .documents
            .iter_mut()
            .filter(|(number, content)| {
                content.can_scroll(node) && (here || Some(**number) != main)
            })
            .collect();
        candidates.sort_unstable_by_key(|(number, _)| (Some(**number) != main, **number));
        if let Some((_, content)) = candidates.into_iter().next() {
            content.scroll(node, to);
        }
    }

    /// Each page says everything again. The documents without a frame may be its own.
    fn forget_page_before(&mut self, next: u32) {
        let framed = self.owners.drain().map(|(shown, _)| shown);
        let gone: Vec<u32> = framed
            .chain(self.main)
            .filter(|gone| *gone != next)
            .collect();
        self.documents
            .retain(|document, _| !gone.contains(document));
        self.names.retain(|_, document| !gone.contains(document));
    }

    /// Puts documents where their frames are, and forgets the oldest of those that have none.
    fn join_frames(&mut self) {
        let mut owners: HashMap<u32, Key> = HashMap::new();
        for (number, document) in &self.documents {
            for (node, frame) in document.frames() {
                // A page inside itself would have no end.
                let shown = self
                    .names
                    .get(frame)
                    .filter(|shown| self.main != Some(**shown));
                let key = Key {
                    document: *number,
                    node,
                };
                if let Some(shown) = shown {
                    // Two frames cannot show the same document: the first keeps it.
                    let owner = owners.entry(*shown).or_insert(key);
                    *owner = key.min(*owner);
                }
            }
        }
        self.owners = owners;
        let alone = |number: &u32| Some(*number) != self.main && !self.owners.contains_key(number);
        let mut orphans: Vec<u32> = self.documents.keys().copied().filter(alone).collect();
        orphans.sort_unstable();
        for orphan in orphans.iter().rev().skip(ORPHANS) {
            self.documents.remove(orphan);
            self.names.retain(|_, number| number != orphan);
        }
    }
}

impl Page {
    pub(crate) fn hear_access(&self, report: &str) {
        // Chromium may finish a sentence after it was asked to stop.
        if self.shared.are_described() {
            let number = || self.shared.next_document();
            lock(&self.access).hear(report.as_bytes(), number);
        }
    }

    pub(crate) fn hear_moves(&self, moves: &str) {
        if self.shared.are_described() {
            lock(&self.access).hear_moves(moves.as_bytes());
        }
    }
}

#[cfg(test)]
mod tests;
