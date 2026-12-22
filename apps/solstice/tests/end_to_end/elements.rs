//! The interface as assistive technologies receive it, and how to point at something in it.

use solstice_domain::geometry::Rect;
use solstice_ui::accesskit::{Node, NodeId, Role, TreeUpdate};
use std::collections::HashMap;
use std::fmt;

/// How to recognise an element: by its role, its name, and what it is in.
#[derive(Clone, Debug, Default)]
pub(crate) struct Query {
    role: Option<Role>,
    name: Option<String>,
    is_partial: bool,
    within: Option<Box<Query>>,
}

pub(crate) fn role(role: Role) -> Query {
    Query {
        role: Some(role),
        ..Query::default()
    }
}

pub(crate) fn button(name: impl Into<String>) -> Query {
    role(Role::Button).named(name)
}

/// The list of tabs, the address and the rest of the sidebar.
pub(crate) fn sidebar() -> Query {
    role(Role::Navigation).named("Sidebar")
}

/// The row of a tab, by its title.
pub(crate) fn tab(title: impl Into<String>) -> Query {
    role(Role::TreeItem).named(title).within(sidebar())
}

impl Query {
    pub(crate) fn named(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }

    pub(crate) fn containing(mut self, part: impl Into<String>) -> Self {
        self.is_partial = true;
        self.named(part)
    }

    pub(crate) fn within(mut self, outer: impl Into<Self>) -> Self {
        self.within = Some(Box::new(outer.into()));
        self
    }

    fn recognises(&self, element: &Element) -> bool {
        let named = |wanted: &String| {
            if self.is_partial {
                element.name.contains(wanted)
            } else {
                element.name == *wanted
            }
        };
        self.role.is_none_or(|role| role == element.role) && self.name.as_ref().is_none_or(named)
    }
}

impl From<&str> for Query {
    fn from(name: &str) -> Self {
        Self::default().named(name)
    }
}

impl fmt::Display for Query {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.role {
            Some(role) => write!(f, "{role:?}")?,
            None => f.write_str("something")?,
        }
        if let Some(name) = &self.name {
            write!(f, " {name:?}")?;
        }
        self.within
            .as_ref()
            .map_or(Ok(()), |outer| write!(f, " in {outer}"))
    }
}

#[derive(Clone, Debug)]
pub(crate) struct Element {
    pub(crate) role: Role,
    pub(crate) name: String,
    pub(crate) value: Option<String>,
    /// Logical pixels of the window.
    pub(crate) bounds: Rect,
    pub(crate) is_selected: bool,
    pub(crate) is_focused: bool,
    depth: usize,
    /// In [`Elements`], from the window to the parent.
    ancestors: Vec<usize>,
}

/// Everything on screen, in reading order.
#[derive(Clone, Debug)]
pub(crate) struct Elements(Vec<Element>);

impl Elements {
    pub(crate) fn new(tree: TreeUpdate) -> Self {
        let root = tree.tree.as_ref().expect("a whole tree").root;
        let nodes: HashMap<NodeId, Node> = tree.nodes.into_iter().collect();
        let mut elements = Self(Vec::new());
        elements.add(&nodes, root, tree.focus, &[]);
        elements
    }

    fn add(&mut self, nodes: &HashMap<NodeId, Node>, id: NodeId, focus: NodeId, above: &[usize]) {
        let node = &nodes[&id];
        let bounds = node.bounds().unwrap_or_default();
        // The name of a text is what it says.
        let is_text = node.role() == Role::Label;
        let name = if is_text { node.value() } else { node.label() };
        let index = self.0.len();
        self.0.push(Element {
            role: node.role(),
            name: name.unwrap_or_default().into(),
            value: node.value().map(str::to_owned),
            bounds: Rect::new(
                bounds.x0 as f32,
                bounds.y0 as f32,
                (bounds.x1 - bounds.x0) as f32,
                (bounds.y1 - bounds.y0) as f32,
            ),
            is_selected: node.is_selected().unwrap_or_default(),
            is_focused: id == focus,
            depth: above.len(),
            ancestors: above.to_vec(),
        });
        let path = [above, &[index]].concat();
        for child in node.children() {
            self.add(nodes, *child, focus, &path);
        }
    }

    pub(crate) fn all(&self, query: &Query) -> Vec<&Element> {
        let is_inside = |element: &&Element| {
            query.within.as_ref().is_none_or(|outer| {
                let outside = self.all(outer);
                let mut ancestors = element.ancestors.iter().map(|index| &self.0[*index]);
                ancestors.any(|ancestor| outside.iter().any(|outer| std::ptr::eq(*outer, ancestor)))
            })
        };
        let elements = self.0.iter().filter(|element| query.recognises(element));
        elements.filter(is_inside).collect()
    }

    pub(crate) fn focused(&self) -> Option<&Element> {
        self.0.iter().find(|element| element.is_focused)
    }
}

/// What a person who listens to the screen would hear, for reports of failures.
impl fmt::Display for Elements {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for element in &self.0 {
            if element.role == Role::GenericContainer {
                continue;
            }
            let indent = "  ".repeat(element.depth);
            write!(f, "{indent}{:?} {:?}", element.role, element.name)?;
            if let Some(value) = &element.value
                && *value != element.name
            {
                write!(f, " = {value:?}")?;
            }
            let marks = [
                (element.is_selected, "selected"),
                (element.is_focused, "focused"),
            ];
            for (_, mark) in marks.iter().filter(|(is_marked, _)| *is_marked) {
                write!(f, " [{mark}]")?;
            }
            writeln!(f)?;
        }
        Ok(())
    }
}
