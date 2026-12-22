use super::{Node, Tree};
use crate::element::ElementId;
use crate::style::{State, StateSet, Style};

/// Has the last word on how elements look.
pub(crate) trait Dresser<M> {
    /// The hover, press and focus of an element.
    fn state_of(&self, id: ElementId) -> StateSet;

    /// Whether the keyboard has just brought the focus to an element or into it.
    fn keyboard_within(&self, id: ElementId) -> bool;

    /// Receives the style the element should have, and gives the one it has for now.
    fn dress(&mut self, node: &mut Node<M>, parent: Option<&Node<M>>);
}

impl<M> Tree<M> {
    /// Resolves every style, from the outside in: texts inherit from their ancestors.
    pub(crate) fn dress(&mut self, dresser: &mut impl Dresser<M>) {
        let mut groups = vec![false; self.nodes.len()];
        for index in 0..self.nodes.len() {
            // Parents come first.
            let (before, rest) = self.nodes.split_at_mut(index);
            let node = &mut rest[0];
            // The text of a popup looks like that of the view, not like that of its button.
            let parent = if node.flags.popup {
                Some(1)
            } else {
                node.parent
            };
            let parent =
                parent.map(|parent| (&before[parent], groups[parent] && !node.flags.popup));
            let group = parent.is_some_and(|(_, group)| group);
            let parent = parent.map(|(parent, _)| parent);

            let state = active_states(node, group, dresser);
            groups[index] = if node.flags.hover_group {
                // What only shows under the pointer must also show to who has none.
                state.contains(State::Hovered) || dresser.keyboard_within(node.id)
            } else {
                group
            };
            node.style = resolve(node, parent, state);
            dresser.dress(node, parent);
        }
    }
}

fn active_states<M>(node: &Node<M>, group: bool, dresser: &impl Dresser<M>) -> StateSet {
    let mut state = StateSet::default();
    if !node.flags.disabled {
        if node.sensitivity != StateSet::default() || node.flags.hover_group {
            state = dresser.state_of(node.id);
        }
        state.set(State::GroupHovered, group);
    }
    state.set(State::Selected, node.flags.selected);
    state.set(State::Open, node.flags.open);
    state.set(State::Disabled, node.flags.disabled);
    state
}

fn resolve<M>(node: &Node<M>, parent: Option<&Node<M>>, state: StateSet) -> Style {
    let mut style = Style::default();
    if let Some(parent) = parent {
        style.text = parent.style.text;
        // What scrolls does not need to be squeezed.
        if parent.style.layout.scrolls_children() {
            style.layout.shrink = 0.0;
        }
    }
    for prop in &node.props {
        style.apply(prop);
    }
    node.states.apply(state, &mut style);
    style
}
