//! The content of a frame, kept up to date from what Chromium says.

use super::describe::{self, is_leaf};
use super::place::Place;
use super::report::{Description, Location, Update};
use accesskit::{Node, Vec2};
use std::collections::{HashMap, HashSet};

/// What we know of a node.
#[derive(Debug)]
pub(super) struct Entry {
    /// What it is. Its children and its place are added when it is told.
    pub(super) node: Node,
    pub(super) place: Place,
    children: Vec<i64>,
}

#[derive(Debug, Default)]
pub(super) struct Document {
    pub(super) root: i64,
    pub(super) focus: i64,
    nodes: HashMap<i64, Entry>,
    /// Of each child, even one that is not described yet. A node has one parent at a time.
    parents: HashMap<i64, i64>,
    /// The nodes others are placed in.
    containers: HashSet<i64>,
    /// The nodes that show another document, with its name.
    frames: HashMap<i64, String>,
    /// Changed since the last time it was asked.
    changed: HashSet<i64>,
}

impl Document {
    pub(super) fn update(&mut self, update: Update) {
        if let Some(document) = update.tree_data {
            self.focus = document.focus_id;
        }
        if update.node_id_to_clear != 0 {
            self.clear(update.node_id_to_clear);
        }
        if update.root_id != 0 && update.root_id != self.root {
            self.root = update.root_id;
        }
        for node in update.nodes {
            self.put(node);
        }
    }

    pub(super) fn get(&self, id: i64) -> Option<&Entry> {
        self.nodes.get(&id)
    }

    pub(super) fn parent(&self, id: i64) -> Option<i64> {
        self.parents.get(&id).copied()
    }

    /// The nodes to tell under this one, each of which has it as its only parent.
    pub(super) fn children(&self, id: i64) -> Vec<i64> {
        let Some(entry) = self.nodes.get(&id) else {
            return Vec::new();
        };
        let mut seen = HashSet::new();
        let children = entry.children.iter().copied().filter(|child| {
            *child != self.root
                && self.parent(*child) == Some(id)
                && self.nodes.contains_key(child)
                && seen.insert(*child)
        });
        children.collect()
    }

    /// Whether what it holds is placed in its own space.
    pub(super) fn is_container(&self, id: i64) -> bool {
        id == self.root || self.containers.contains(&id) || self.frames.contains_key(&id)
    }

    /// Name of the document this node shows.
    pub(super) fn frame(&self, id: i64) -> Option<&str> {
        self.frames.get(&id).map(String::as_str)
    }

    pub(super) fn frames(&self) -> impl Iterator<Item = (i64, &str)> {
        self.frames
            .iter()
            .map(|(node, name)| (*node, name.as_str()))
    }

    /// The node this one is placed in.
    pub(super) fn container(&self, id: i64) -> Option<i64> {
        if id == self.root {
            return None;
        }
        let container = self.nodes.get(&id)?.place.container;
        let known = container.filter(|container| self.nodes.contains_key(container));
        Some(known.unwrap_or(self.root))
    }

    pub(super) fn move_node(&mut self, id: i64, location: &Location) {
        let Some(entry) = self.nodes.get_mut(&id) else {
            return;
        };
        let before = entry.place.clone();
        entry.place.go_to(location);
        if entry.place != before {
            let container = entry.place.container;
            self.changed.insert(id);
            self.hold(container);
        }
    }

    pub(super) fn can_scroll(&self, id: i64) -> bool {
        let node = self.nodes.get(&id).map(|entry| &entry.node);
        node.is_some_and(|node| node.scroll_x().or(node.scroll_y()).is_some())
    }

    pub(super) fn scroll(&mut self, id: i64, to: Vec2) {
        let entry = self.nodes.get_mut(&id);
        if let Some(entry) = entry.filter(|entry| entry.place.scroll != to) {
            entry.place.scroll = to;
            entry.node.set_scroll_x(to.x);
            entry.node.set_scroll_y(to.y);
            self.changed.insert(id);
        }
    }

    pub(super) fn has_changed(&self) -> bool {
        !self.changed.is_empty()
    }

    pub(super) fn take_changed(&mut self) -> HashSet<i64> {
        std::mem::take(&mut self.changed)
    }

    fn put(&mut self, node: Description) {
        let id = node.id;
        let place = Place::new(&node);
        match node.attributes.text("childTreeId") {
            Some(frame) => self.frames.insert(id, frame.to_owned()),
            None => self.frames.remove(&id),
        };
        let entry = Entry {
            node: describe::node(&node),
            children: if is_leaf(&node) {
                Vec::new()
            } else {
                node.child_ids
            },
            place,
        };
        self.hold(entry.place.container);
        for child in &entry.children {
            self.parents.insert(*child, id);
        }
        let kept: HashSet<i64> = entry.children.iter().copied().collect();
        let old = self.nodes.insert(id, entry);
        self.changed.insert(id);
        for child in old.into_iter().flat_map(|old| old.children) {
            if !kept.contains(&child) && self.parent(child) == Some(id) {
                self.remove(child);
            }
        }
    }

    fn hold(&mut self, container: Option<i64>) {
        if let Some(container) = container.filter(|id| self.containers.insert(*id)) {
            self.changed.insert(container);
        }
    }

    fn clear(&mut self, id: i64) {
        self.changed.insert(id);
        let children = self.nodes.get_mut(&id).map(|entry| &mut entry.children);
        for child in children.map(std::mem::take).into_iter().flatten() {
            if self.parent(child) == Some(id) {
                self.remove(child);
            }
        }
    }

    /// Forgets a node and all it holds.
    fn remove(&mut self, id: i64) {
        let mut pending = vec![id];
        while let Some(id) = pending.pop() {
            self.parents.remove(&id);
            self.containers.remove(&id);
            self.frames.remove(&id);
            let Some(entry) = self.nodes.remove(&id) else {
                continue;
            };
            let children = entry.children.into_iter();
            pending.extend(children.filter(|child| self.parent(*child) == Some(id)));
        }
    }
}
