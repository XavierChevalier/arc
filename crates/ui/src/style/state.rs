use super::{Prop, Style, Styled};

/// Style properties to add over the base style, for instance while the pointer is over an element.
#[derive(Clone, Debug, Default, PartialEq)]
#[must_use = "a refinement has an effect only if it is returned"]
pub struct Refinement(pub(crate) Vec<Prop>);

impl Styled for Refinement {
    fn with(mut self, prop: Prop) -> Self {
        self.0.push(prop);
        self
    }
}

/// A condition an element can be in. When several hold, the refinements of the later ones win, in
/// this order: hovering a selected row leaves it looking selected.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum State {
    /// The pointer is over the closest ancestor marked with `hover_group`.
    GroupHovered,
    Hovered,
    /// Has keyboard focus, however it got it.
    Focused,
    /// Has keyboard focus and the keyboard was used last: the moment to show a focus ring.
    FocusVisible,
    Selected,
    /// Shows a menu or a popover of its own.
    Open,
    /// Something that the element accepts is carried over it.
    DropTarget,
    Pressed,
    /// Being carried by the pointer.
    Dragged,
    Disabled,
}

impl State {
    pub(crate) const BY_PRIORITY: [Self; 10] = [
        Self::GroupHovered,
        Self::Hovered,
        Self::Focused,
        Self::FocusVisible,
        Self::Selected,
        Self::Open,
        Self::DropTarget,
        Self::Pressed,
        Self::Dragged,
        Self::Disabled,
    ];
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct StateSet(u16);

impl StateSet {
    pub(crate) fn contains(self, state: State) -> bool {
        self.0 & (1 << state as u8) != 0
    }

    pub(crate) fn set(&mut self, state: State, on: bool) {
        let bit = 1 << state as u8;
        if on {
            self.0 |= bit;
        } else {
            self.0 &= !bit;
        }
    }

    pub(crate) fn intersects(self, other: Self) -> bool {
        self.0 & other.0 != 0
    }
}

/// The refinements of an element, kept in the order they were written.
#[derive(Clone, Debug, Default)]
pub(crate) struct StateStyles(Vec<(State, Refinement)>);

impl StateStyles {
    pub(crate) fn add(&mut self, state: State, refinement: Refinement) {
        self.0.push((state, refinement));
    }

    /// The states that change how the element looks.
    pub(crate) fn sensitivity(&self) -> StateSet {
        let mut states = StateSet::default();
        for (state, _) in &self.0 {
            states.set(*state, true);
        }
        states
    }

    pub(crate) fn apply(&self, active: StateSet, style: &mut Style) {
        if self.0.is_empty() {
            return;
        }
        for state in State::BY_PRIORITY {
            if !active.contains(state) {
                continue;
            }
            let matching = self.0.iter().filter(|(when, _)| *when == state);
            for prop in matching.flat_map(|(_, refinement)| &refinement.0) {
                style.apply(prop);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::style::PaintStyle;

    fn opacity(active: &[State], styles: &StateStyles) -> f32 {
        let mut set = StateSet::default();
        for state in active {
            set.set(*state, true);
        }
        let mut style = Style::default();
        styles.apply(set, &mut style);
        style.look.opacity
    }

    #[test]
    fn the_strongest_state_wins_whatever_the_order_of_writing() {
        let mut styles = StateStyles::default();
        styles.add(State::Pressed, Refinement::default().opacity(0.25));
        styles.add(State::Hovered, Refinement::default().opacity(0.5));
        let resolved = opacity(&[State::Hovered, State::Pressed], &styles);
        assert!((resolved - 0.25).abs() < f32::EPSILON);
        assert!((opacity(&[State::Hovered], &styles) - 0.5).abs() < f32::EPSILON);
        assert!((opacity(&[], &styles) - 1.0).abs() < f32::EPSILON);
    }
}
