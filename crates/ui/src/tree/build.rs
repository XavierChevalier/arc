use super::{Index, Measure, Node, Place, Shown, Tree};
use crate::element::{Element, ElementId};
use crate::geometry::Point;
use crate::style::Style;

/// What a view leaves out because it depends on the past: open menus, the rows of a list that can
/// be seen, elements on their way out.
pub(crate) trait Past<M> {
    /// Adds the children that only the toolkit knows about.
    fn expand(&mut self, id: ElementId, element: &mut Element<M>);

    /// The children of `parent` that are gone from the view but not from the screen.
    fn departed(&mut self, parent: ElementId, present: &[ElementId]) -> Vec<Departed<M>>;
}

pub(crate) struct Departed<M> {
    pub id: ElementId,
    /// The sibling it follows, unless it comes first.
    pub after: Option<ElementId>,
    pub element: Element<M>,
}

impl<M> Tree<M> {
    /// Flattens the view and gives each element its identity. Styles are not resolved yet: they
    /// depend on which elements have the focus, which depends on which elements exist.
    pub(crate) fn build(root: Element<M>, past: &mut impl Past<M>) -> Self {
        let mut tree = Self::default();
        // Children wait here until their parent is reached.
        let mut waiting = vec![tree.add(ElementId::ROOT, None, root, past)];
        let mut parent = 0;
        while parent < tree.nodes.len() {
            let children = std::mem::take(&mut waiting[parent]);
            let family = tree.name_children(parent, children, past);
            let first = tree.nodes.len();
            tree.nodes[parent].children = first..first + family.len();
            for (id, child) in family {
                let children = tree.add(id, Some(parent), child, past);
                waiting.push(children);
            }
            parent += 1;
        }
        tree.order();
        tree
    }

    fn name_children(
        &mut self,
        parent: Index,
        children: Vec<Element<M>>,
        past: &mut impl Past<M>,
    ) -> Vec<(ElementId, Element<M>)> {
        let parent = self.nodes[parent].id;
        let mut unnamed = 0;
        let mut names = Vec::with_capacity(children.len());
        for child in &children {
            let mut id = match (child.id, &child.key) {
                (Some(id), _) => id,
                (None, Some(key)) => ElementId::keyed(parent, key),
                (None, None) => {
                    unnamed += 1;
                    ElementId::positional(parent, unnamed)
                }
            };
            if self.index.contains_key(&id) {
                let name = child.key.as_ref().map(ToString::to_string);
                self.duplicate_keys.extend(name);
            }
            while self.index.contains_key(&id) {
                id = id.disambiguated();
            }
            // Reserved until the element has its place.
            self.index.insert(id, Index::MAX);
            names.push(id);
        }
        let departed = past.departed(parent, &names);
        let mut family: Vec<_> = names.into_iter().zip(children).collect();
        for Departed { id, after, element } in departed {
            let position = |after| family.iter().position(|(id, _)| *id == after);
            let position = after.and_then(position).map_or(0, |position| position + 1);
            family.insert(position, (id, element));
        }
        family
    }

    /// Returns the children, to be added later.
    fn add(
        &mut self,
        id: ElementId,
        parent: Option<Index>,
        mut element: Element<M>,
        past: &mut impl Past<M>,
    ) -> Vec<Element<M>> {
        past.expand(id, &mut element);
        let mut flags = element.flags;
        if let Some(parent) = parent {
            let inherited = &self.nodes[parent].flags;
            flags.disabled |= inherited.disabled;
            flags.leaving |= inherited.leaving;
            flags.ignore_pointer |= inherited.ignore_pointer;
        }
        self.index.insert(id, self.nodes.len());
        self.nodes.push(Node {
            id,
            key: element.key,
            parent,
            children: 0..0,
            content: element.content,
            handlers: element.handlers,
            semantics: element.semantics,
            tooltip: element.tooltip,
            flags,
            sensitivity: element.states.sensitivity(),
            props: element.props,
            states: element.states,
            motion: element.motion,
            style: Style::default(),
            shown: Shown::default(),
            collapse: None,
            displacement: [0.0; 4],
            list: element.list,
            field: element.field,
            popups: element.popups,
            scroll: Point::default(),
            scrollbars: [None; 2],
            measure: Measure::default(),
            place: Place::default(),
        });
        element.children
    }

    fn order(&mut self) {
        let mut order = Vec::with_capacity(self.nodes.len());
        self.walk(0, |_| true, &mut order);
        self.reading_order = order;
    }
}
