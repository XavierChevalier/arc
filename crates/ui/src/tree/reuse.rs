use super::{Node, Tree};
use crate::style::Type;

impl<M> Tree<M> {
    /// Takes over the measures of the previous frame wherever nothing changed. An element is
    /// measured again only if it, or something inside it, is different.
    pub(crate) fn reuse_measures(&mut self, previous: &mut Self) {
        let mut unchanged = vec![false; self.nodes.len()];
        // Backwards: children are decided before their parent.
        for index in (0..self.nodes.len()).rev() {
            let node = &self.nodes[index];
            let Some(&old_index) = previous.index.get(&node.id) else {
                continue;
            };
            let old = &previous.nodes[old_index];
            let same_children = node.children.len() == old.children.len()
                && node
                    .children
                    .clone()
                    .zip(old.children.clone())
                    .all(|(child, old_child)| {
                        unchanged[child] && self.nodes[child].id == previous.nodes[old_child].id
                    });
            if same_children && same_measure(node, old) {
                // Unfolding shows more of the same: only the ancestors have to know.
                unchanged[index] = node.collapse == old.collapse;
                self.nodes[index].measure = std::mem::take(&mut previous.nodes[old_index].measure);
            }
        }
    }
}

fn same_measure<M>(node: &Node<M>, old: &Node<M>) -> bool {
    let text_matters = matches!(node.content, crate::element::Content::Text(_));
    node.style.layout == old.style.layout
        && node.content.same_layout(&old.content)
        && (!text_matters || same_type(&node.style.text, &old.style.text))
}

/// Colour and alignment do not change the shape of a text.
fn same_type(a: &Type, b: &Type) -> bool {
    let ignored = Type {
        color: b.color,
        align: b.align,
        ..*a
    };
    ignored == *b
}
