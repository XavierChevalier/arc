//! What there is to say, given what was said before.

use super::document::Document;
use super::{Access, Key, PageDescription, Telling};
use accesskit::{Affine, Node, NodeId};
use std::collections::{HashMap, HashSet};

/// Deeper than any page. Only a broken description goes further.
const DEEPEST: usize = 10_000;

impl Access {
    /// `None` when there is nothing to say. Chromium counts in pixels of the screen, `scale` of
    /// which make one of ours.
    pub(crate) fn tell(&mut self, telling: Telling, scale: f64) -> Option<PageDescription> {
        let root = self.root()?;
        let changed = self.take_changed();
        let everything = telling == Telling::Everything || self.told_root != Some(root);
        let is_rescaled = self.told_scale != Some(scale);
        let mut nodes = Vec::new();
        // The whole page is gone through, to find what holds something else than before. What is
        // under a node may change in too many ways to be followed one by one.
        let mut told = HashMap::with_capacity(self.told.len());
        let mut pending = vec![root];
        while let Some(key) = pending.pop() {
            let children = self.children(key);
            let around = self.around(key);
            let is_known = !everything
                && self.told.get(&key) == Some(&children)
                && !changed.contains(&key)
                && !(key == root && is_rescaled)
                // It moves with what it is placed in, wherever that is.
                && around == Affine::default();
            if !is_known && let Some(mut node) = self.describe(key, &children, around) {
                if key == root {
                    let inside = node.transform().copied().unwrap_or_default();
                    node.set_transform(Affine::scale(1.0 / scale) * inside);
                }
                nodes.push((key.id(), node));
            }
            pending.extend(children.iter().copied());
            told.insert(key, children);
        }
        self.told = told;
        self.told_root = Some(root);
        self.told_scale = Some(scale);
        let focus = self.focus().unwrap_or_else(|| root.id());
        self.has_heard = false;
        let moved = self.told_focus.replace(focus) != Some(focus);
        (!nodes.is_empty() || moved).then(|| PageDescription {
            root: root.id(),
            nodes,
            focus,
        })
    }

    pub(crate) fn has_news(&self) -> bool {
        self.root().is_some()
            && (self.has_heard || self.documents.values().any(Document::has_changed))
    }

    pub(crate) fn knows(&self, id: NodeId) -> bool {
        self.told.keys().any(|key| key.id() == id)
    }

    fn root(&self) -> Option<Key> {
        let document = self.main?;
        self.root_of(document)
    }

    fn root_of(&self, document: u32) -> Option<Key> {
        let content = self.documents.get(&document)?;
        let node = content.root;
        content.get(node).map(|_| Key { document, node })
    }

    fn take_changed(&mut self) -> HashSet<Key> {
        let mut changed = HashSet::new();
        for (document, content) in &mut self.documents {
            let nodes = content.take_changed().into_iter();
            changed.extend(nodes.map(|node| Key {
                document: *document,
                node,
            }));
        }
        changed
    }

    fn children(&self, key: Key) -> Vec<Key> {
        let Some(content) = self.documents.get(&key.document) else {
            return Vec::new();
        };
        if let Some(shown) = self.shown_by(key) {
            return self.root_of(shown).into_iter().collect();
        }
        let children = content.children(key.node).into_iter();
        children.map(|node| Key { node, ..key }).collect()
    }

    /// The document in this frame.
    fn shown_by(&self, key: Key) -> Option<u32> {
        let frame = self.documents.get(&key.document)?.frame(key.node)?;
        let shown = *self.names.get(frame)?;
        (self.owners.get(&shown) == Some(&key)).then_some(shown)
    }

    fn focus(&self) -> Option<NodeId> {
        let document = self.names.get(&self.focused).copied().or(self.main)?;
        let node = self.documents.get(&document)?.focus;
        let key = Key { document, node };
        self.told.contains_key(&key).then(|| key.id())
    }

    fn around(&self, key: Key) -> Affine {
        let content = self.documents.get(&key.document);
        content.map_or_else(Affine::default, |content| around(content, key.node))
    }

    fn describe(&self, key: Key, children: &[Key], around: Affine) -> Option<Node> {
        let content = self.documents.get(&key.document)?;
        let entry = content.get(key.node)?;
        let mut node = entry.node.clone();
        node.set_children(children.iter().map(|child| child.id()).collect::<Vec<_>>());
        let (transform, bounds) = if content.is_container(key.node) {
            (around * entry.place.of_content(), entry.place.in_content())
        } else {
            let bounds = entry.place.in_container();
            (
                Affine::default(),
                bounds.map(|bounds| around.transform_rect_bbox(bounds)),
            )
        };
        if transform != Affine::default() {
            node.set_transform(transform);
        }
        if let Some(bounds) = bounds {
            node.set_bounds(bounds);
        }
        Some(node)
    }
}

/// From the space a node is placed in to the one its parents were told in. They are nearly always
/// the same.
fn around(content: &Document, node: i64) -> Affine {
    let Some(container) = content.container(node) else {
        return Affine::default();
    };
    let mut parent = content.parent(node);
    for _ in 0..DEEPEST {
        match parent {
            Some(node) if !content.is_container(node) => parent = content.parent(node),
            _ => break,
        }
    }
    match parent {
        Some(parent) if parent != container => {
            space(content, parent).inverse() * space(content, container)
        }
        _ => Affine::default(),
    }
}

/// From the space of what a node holds to the one of the document.
fn space(content: &Document, node: i64) -> Affine {
    let mut transform = Affine::default();
    let mut next = Some(node);
    for _ in 0..DEEPEST {
        let Some(entry) = next.and_then(|node| content.get(node)) else {
            break;
        };
        transform = entry.place.of_content() * transform;
        next = next.and_then(|node| content.container(node));
    }
    transform
}
