//! A screen in words.

use crate::element::Content;
use crate::scene::Rect;
use crate::semantics::{accessible_name, accessible_value, exposed_children, is_expanded, role};
use crate::tree::{Index, Node, Tree};
use crate::ui::Ui;
use std::fmt::Write;

pub(super) fn semantic<M: Clone + 'static>(ui: &Ui<M>) -> String {
    let mut text = String::new();
    let tree = ui.tree();
    let mut pending = vec![(0, 0)];
    while let Some((index, depth)) = pending.pop() {
        if index != 0 {
            let line = semantic_line(ui, tree, index);
            let _ = writeln!(text, "{:indent$}{line}", "", indent = (depth - 1) * 2);
        }
        let children = exposed_children(tree, index);
        pending.extend(children.into_iter().rev().map(|child| (child, depth + 1)));
    }
    text
}

fn semantic_line<M: Clone + 'static>(ui: &Ui<M>, tree: &Tree<M>, index: Index) -> String {
    let node = &tree.nodes[index];
    let mut line = role(node).map_or_else(String::new, |role| format!("{role:?}"));
    if let Some(name) = accessible_name(tree, index) {
        let _ = write!(line, " {name:?}");
    }
    if let Some(value) = accessible_value(node) {
        let _ = write!(line, " value={value:?}");
    }
    let checked = node
        .semantics
        .as_ref()
        .and_then(|semantics| semantics.checked);
    if let Some(checked) = checked {
        line.push_str(if checked { " on" } else { " off" });
    }
    if let Some(expanded) = is_expanded(node) {
        line.push_str(if expanded { " open" } else { " closed" });
    }
    if node.flags.selected {
        line.push_str(" selected");
    }
    if node.flags.disabled {
        line.push_str(" disabled");
    }
    if ui.focused_id() == Some(node.id) {
        line.push_str(" focused");
    }
    line
}

pub(super) fn layout<M: Clone + 'static>(ui: &Ui<M>) -> String {
    let mut text = String::new();
    let tree = ui.tree();
    // The invisible root is left out.
    for index in tree.reading_order.iter().skip(1) {
        let node = &tree.nodes[*index];
        let depth = tree.path(*index).count() - 2;
        let _ = writeln!(
            text,
            "{:indent$}{}",
            "",
            layout_line(node),
            indent = depth * 2
        );
    }
    text
}

fn layout_line<M>(node: &Node<M>) -> String {
    let mut line = match &node.content {
        Content::None => "box".to_owned(),
        other => format!("{other:?}"),
    };
    if let Some(key) = &node.key {
        let _ = write!(line, " #{key}");
    }
    let Rect {
        x,
        y,
        width,
        height,
    } = node.place.window_rect();
    let _ = write!(line, " [{x} {y} {width}x{height}]");
    if node.floats() {
        let _ = write!(line, " layer {}", node.place.layer);
    }
    line
}
