use crate::element::{ElementId, ElementKey};
use crate::layout::is_visible;
use crate::scene::Rect;
use crate::semantics::{self, accessible_name, exposed_children};
use crate::tree::{Index, Tree};
use crate::ui::Ui;
use accesskit::Role;
use std::fmt;

/// How to recognise an element. A plain string is a name: `screen.click("Back")`.
#[derive(Clone, Debug, Default)]
#[must_use = "a query finds nothing on its own"]
pub struct Query {
    role: Option<Role>,
    name: Option<Name>,
    key: Option<ElementKey>,
    within: Option<Box<Query>>,
}

#[derive(Clone, Debug)]
enum Name {
    Is(String),
    Contains(String),
}

/// A button with this name.
pub fn button(name: impl Into<String>) -> Query {
    role(Role::Button).named(name)
}

/// A text on its own, not the name of a control.
pub fn label(text: impl Into<String>) -> Query {
    role(Role::Label).named(text)
}

/// Any element with this role.
pub fn role(role: Role) -> Query {
    Query {
        role: Some(role),
        ..Query::default()
    }
}

/// An element by its key, even if it has no role. A last resort: users do not see keys.
pub fn key(key: impl Into<ElementKey>) -> Query {
    Query {
        key: Some(key.into()),
        ..Query::default()
    }
}

impl Query {
    pub fn named(mut self, name: impl Into<String>) -> Self {
        self.name = Some(Name::Is(name.into()));
        self
    }

    pub fn containing(mut self, part: impl Into<String>) -> Self {
        self.name = Some(Name::Contains(part.into()));
        self
    }

    /// Only inside the elements that match `outer`.
    pub fn within(mut self, outer: impl Into<Self>) -> Self {
        self.within = Some(Box::new(outer.into()));
        self
    }

    fn matches<M>(&self, tree: &Tree<M>, index: Index) -> bool {
        let node = &tree.nodes[index];
        let name = || accessible_name(tree, index).unwrap_or_default();
        self.role
            .is_none_or(|role| semantics::role(node) == Some(role))
            && self
                .key
                .as_ref()
                .is_none_or(|key| node.key.as_ref() == Some(key))
            && match &self.name {
                None => true,
                Some(Name::Is(expected)) => name() == *expected,
                Some(Name::Contains(part)) => name().contains(part),
            }
    }
}

impl From<&str> for Query {
    fn from(name: &str) -> Self {
        Self::default().named(name)
    }
}

impl From<&Query> for Query {
    fn from(query: &Query) -> Self {
        query.clone()
    }
}

impl fmt::Display for Query {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.role {
            Some(role) => write!(f, "{role:?}")?,
            None => f.write_str("element")?,
        }
        match &self.name {
            Some(Name::Is(name)) => write!(f, " named {name:?}")?,
            Some(Name::Contains(part)) => write!(f, " with {part:?} in its name")?,
            None => {}
        }
        if let Some(key) = &self.key {
            write!(f, " with key {key}")?;
        }
        match &self.within {
            Some(outer) => write!(f, " within {outer}"),
            None => Ok(()),
        }
    }
}

/// An element as it was when it was found.
#[derive(Clone, Debug)]
#[expect(clippy::struct_excessive_bools, reason = "independent facts")]
pub struct Found {
    pub id: ElementId,
    pub key: Option<ElementKey>,
    pub role: Option<Role>,
    pub name: String,
    pub value: Option<String>,
    /// Of a slider or a progress bar.
    pub amount: Option<f32>,
    pub description: Option<String>,
    /// In window coordinates.
    pub bounds: Rect,
    /// Some of it is in the window and not cut by an ancestor.
    pub visible: bool,
    pub focused: bool,
    pub hovered: bool,
    pub disabled: bool,
    pub selected: bool,
    pub checked: Option<bool>,
    pub expanded: Option<bool>,
}

pub(super) fn search<M: Clone + 'static>(ui: &Ui<M>, query: &Query) -> Vec<Found> {
    let found = indices(ui.tree(), query);
    found.into_iter().map(|index| describe(ui, index)).collect()
}

fn indices<M>(tree: &Tree<M>, query: &Query) -> Vec<Index> {
    // A key designates any element; the rest is about what is exposed to assistive technologies.
    let mut candidates = if query.key.is_some() {
        tree.reading_order.clone()
    } else {
        exposed(tree)
    };
    if let Some(outer) = &query.within {
        let outer = indices(tree, outer);
        candidates.retain(|index| {
            let id = tree.nodes[*index].id;
            let inside =
                |outer: &Index| outer != index && tree.is_within(id, tree.nodes[*outer].id);
            outer.iter().any(inside)
        });
    }
    candidates.retain(|index| query.matches(tree, *index));
    candidates
}

/// Every element told to assistive technologies, in reading order, without the window.
fn exposed<M>(tree: &Tree<M>) -> Vec<Index> {
    let mut found = Vec::new();
    let mut pending = vec![0];
    while let Some(index) = pending.pop() {
        found.push(index);
        let mut children = exposed_children(tree, index);
        children.reverse();
        pending.append(&mut children);
    }
    found.remove(0);
    found
}

pub(super) fn focused<M: Clone + 'static>(ui: &Ui<M>) -> Option<Found> {
    let index = ui.tree().index.get(&ui.focused_id()?)?;
    Some(describe(ui, *index))
}

fn describe<M: Clone + 'static>(ui: &Ui<M>, index: Index) -> Found {
    let tree = ui.tree();
    let node = &tree.nodes[index];
    let semantics = node.semantics.clone().unwrap_or_default();
    let description = semantics::accessible_description(node).map(str::to_owned);
    Found {
        id: node.id,
        key: node.key.clone(),
        role: semantics::role(node),
        name: accessible_name(tree, index).unwrap_or_default(),
        value: semantics::accessible_value(node).map(Into::into),
        amount: semantics.amount.map(|(amount, _)| amount),
        description,
        bounds: node.place.window_rect(),
        visible: is_visible(&node.place),
        focused: ui.focused_id() == Some(node.id),
        hovered: ui.is_hovered(node.id),
        disabled: node.flags.disabled,
        selected: node.flags.selected,
        checked: semantics.checked,
        expanded: semantics::is_expanded(node),
    }
}
