//! What the tree means: the elements worth telling about, their role and their name. Shared by the
//! accessibility tree and by the test harness, so that a test finds what a screen reader finds.

use crate::element::{Content, Opening, named_by_content};
use crate::tree::{Index, Node, Tree};
use accesskit::Role;
use std::borrow::Cow;

/// The role of an element, or `None` if it is only there for the layout.
pub(crate) fn role<M>(node: &Node<M>) -> Option<Role> {
    let semantics = node.semantics.as_ref();
    if let Some(role) = semantics.and_then(|semantics| semantics.role) {
        return Some(role);
    }
    let labelled = semantics.is_some_and(|semantics| semantics.label.is_some());
    match &node.content {
        Content::Text(content) => (!content.text.is_empty()).then_some(Role::Label),
        Content::Surface(_) => Some(Role::WebView),
        _ if node.activates() => Some(Role::Button),
        _ if node.handlers.as_ref().is_some_and(|h| h.adjust.is_some()) => Some(Role::Slider),
        _ if node.flags.focus_trap => Some(Role::Dialog),
        Content::Icon(_) | Content::Picture { .. } | Content::Custom(_) if labelled => {
            Some(Role::Image)
        }
        _ if labelled || node.flags.focusable => Some(Role::Group),
        _ => None,
    }
}

fn is_hidden<M>(node: &Node<M>) -> bool {
    let semantics = node.semantics.as_ref();
    node.flags.leaving || semantics.is_some_and(|semantics| semantics.hidden)
}

/// The closest descendants that mean something, skipping the boxes in between.
pub(crate) fn exposed_children<M>(tree: &Tree<M>, index: Index) -> Vec<Index> {
    let parent = &tree.nodes[index];
    // The texts of a button are its name already.
    let speaks_for_texts = role(parent).is_some_and(named_by_content);
    let mut found = Vec::new();
    let mut pending: Vec<Index> = parent.children.clone().rev().collect();
    while let Some(index) = pending.pop() {
        let node = &tree.nodes[index];
        if is_hidden(node) {
            continue;
        }
        match role(node) {
            Some(Role::Label) if speaks_for_texts => {}
            Some(_) => found.push(index),
            None => pending.extend(node.children.clone().rev()),
        }
    }
    found
}

/// What an element holds, in words.
pub(crate) fn accessible_value<M>(node: &Node<M>) -> Option<Cow<'_, str>> {
    let said = node.semantics.as_ref().and_then(|s| s.value.as_deref());
    if let Some(value) = said {
        return Some(value.into());
    }
    let field = node.field.as_ref()?;
    Some(if field.masked {
        "•".repeat(field.value.chars().count()).into()
    } else {
        field.value.as_str().into()
    })
}

/// What to say of an element after its name. A tooltip that only repeats the name is for the eyes.
pub(crate) fn accessible_description<M>(node: &Node<M>) -> Option<&str> {
    let semantics = node.semantics.as_ref();
    let label = semantics.and_then(|semantics| semantics.label.as_deref());
    let tooltip = node
        .tooltip
        .as_deref()
        .filter(|words| Some(*words) != label);
    let description = semantics.and_then(|semantics| semantics.description.as_deref());
    description.or(tooltip)
}

/// Whether something that unfolds is unfolded.
pub(crate) fn is_expanded<M>(node: &Node<M>) -> Option<bool> {
    let told = node
        .semantics
        .as_ref()
        .and_then(|semantics| semantics.expanded);
    let mut popups = node.popups.iter();
    let unfolds = popups.any(|popup| popup.opening != Opening::Context);
    told.or(unfolds.then_some(node.flags.open))
}

/// The words that designate an element.
pub(crate) fn accessible_name<M>(tree: &Tree<M>, index: Index) -> Option<String> {
    let node = &tree.nodes[index];
    let label = node.semantics.as_ref().and_then(|s| s.label.as_ref());
    if let Some(label) = label {
        return Some(label.to_string());
    }
    if let Content::Text(content) = &node.content {
        return Some(content.text.to_string());
    }
    let from_content = role(node).filter(|role| named_by_content(*role));
    let name = from_content.map(|_| inner_text(tree, index));
    let name = name.filter(|name| !name.is_empty());
    name.or_else(|| node.tooltip.as_ref().map(ToString::to_string))
}

/// The texts inside an element, leaving out those of the controls it holds.
fn inner_text<M>(tree: &Tree<M>, index: Index) -> String {
    let mut words: Vec<&str> = Vec::new();
    let mut pending: Vec<Index> = tree.nodes[index].children.clone().rev().collect();
    while let Some(index) = pending.pop() {
        let node = &tree.nodes[index];
        if is_hidden(node) {
            continue;
        }
        match (&node.content, role(node)) {
            (Content::Text(content), Some(Role::Label)) => words.push(&content.text),
            (_, None) => pending.extend(node.children.clone().rev()),
            _ => {}
        }
    }
    words.join(" ")
}
