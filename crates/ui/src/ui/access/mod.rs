//! The view as told to assistive technologies, and what they ask for.

mod actions;
mod describe;
mod runs;

use super::Ui;
use crate::element::{Content, ElementId};
use crate::semantics::{accessible_name, exposed_children, role};
use crate::tree::{Index, Node};
use accesskit::{Affine, NodeId, Role, TreeId, TreeInfo, TreeUpdate};
use describe::bounds;

impl<M: Clone + 'static> Ui<M> {
    /// The whole accessibility tree. Coordinates are physical pixels of the window.
    pub fn accessibility_tree(&self) -> TreeUpdate {
        let mut nodes = Vec::new();
        let mut pending = vec![0];
        if self.tree.nodes.is_empty() {
            // Asked before the first view: a tree without its root would be refused.
            nodes.push((node_id(ElementId::ROOT), self.describe_window()));
            pending.clear();
        }
        while let Some(index) = pending.pop() {
            let children = exposed_children(&self.tree, index);
            let mut node = self.describe(index);
            node.set_children(self.ids(&children));
            let id = self.tree.nodes[index].id;
            nodes.extend(self.describe_field(id, &mut node));
            nodes.push((node_id(id), node));
            pending.extend(children);
        }
        let focus = self.focused_id().filter(|id| self.is_exposed(*id));
        TreeUpdate {
            nodes,
            tree: Some(TreeInfo::new(node_id(ElementId::ROOT))),
            tree_id: TreeId::ROOT,
            focus: node_id(focus.unwrap_or(ElementId::ROOT)),
        }
    }

    fn ids(&self, children: &[Index]) -> Vec<NodeId> {
        let ids = children.iter().map(|child| self.tree.nodes[*child].id);
        ids.map(node_id).collect()
    }

    fn is_exposed(&self, id: ElementId) -> bool {
        let hidden = |node: &Node<M>| node.semantics.as_ref().is_some_and(|s| s.hidden);
        self.tree.contains(id) && !self.tree.path_of(id).any(hidden)
    }

    fn describe_window(&self) -> accesskit::Node {
        let mut window = accesskit::Node::new(Role::Window);
        window.set_transform(Affine::scale(self.viewport.scale.into()));
        window.set_bounds(bounds(self.viewport.rect()));
        window
    }

    fn describe(&self, index: Index) -> accesskit::Node {
        if index == 0 {
            return self.describe_window();
        }
        let tree = &self.tree;
        let node = &tree.nodes[index];
        let role = role(node).unwrap_or(Role::GenericContainer);
        let mut access = accesskit::Node::new(role);
        access.set_bounds(bounds(node.place.window_rect()));
        if let (Role::Label, Content::Text(content)) = (role, &node.content) {
            access.set_value(content.text.as_ref());
        } else if let Some(name) = accessible_name(tree, index) {
            access.set_label(name);
        }
        describe::state(node, &mut access);
        describe::popups(node, &mut access);
        describe::actions(node, &mut access);
        if let Some((position, limit)) = self.scroll_of(node.id) {
            describe::scroll(position, limit, &mut access);
        }
        access
    }
}

fn node_id(id: ElementId) -> NodeId {
    NodeId(id.0)
}
